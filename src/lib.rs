use std::{
    collections::HashMap,
    fmt::Debug,
    io::{self, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Sender},
    thread::{Scope, ScopedJoinHandle},
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("could not open stdin")]
    MissingStdin,
}

#[derive(Debug)]
enum FzfCommand<T> {
    AddChoice(T),
    Shutdown,
}

pub struct FuzzyFinder<'scope, 'env, T> {
    thread: ScopedJoinHandle<'scope, HashMap<String, T>>,
    sender: ChoiceSender<'scope, 'env, T>,
    command: Child,
}

#[derive(Clone)]
pub struct ChoiceSender<'scope, 'env, T> {
    sender: Sender<FzfCommand<T>>,
    scope: &'scope Scope<'scope, 'env>,
}

#[derive(Debug, Error)]
#[error("channel disconnected")]
pub struct AddChoiceError;

pub trait FzfChoice {
    fn label(&self) -> String;
}

impl FzfChoice for String {
    fn label(&self) -> String {
        self.clone()
    }
}

impl FzfChoice for &str {
    fn label(&self) -> String {
        self.to_owned().to_owned()
    }
}

impl<T> ChoiceSender<'_, '_, T> {
    pub fn add_choice(&self, choice: T) -> Result<(), AddChoiceError> {
        self.sender
            .send(FzfCommand::AddChoice(choice))
            .map_err(|_| AddChoiceError)
    }

    pub fn finish(&self) {
        let _ = self.sender.send(FzfCommand::Shutdown);
    }
}

impl<'scope, 'env, T: FzfChoice + Send + Debug + 'scope> FuzzyFinder<'scope, 'env, T> {
    pub fn with_scope(scope: &'scope Scope<'scope, 'env>) -> Result<Self, Error> {
        let mut command = Command::new("fzf")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut stdin = command.stdin.take().ok_or(Error::MissingStdin)?;

        let (sender, receiver) = mpsc::channel::<FzfCommand<T>>();
        let thread = scope.spawn(move || {
            let mut choices = HashMap::new();
            for command in receiver {
                match command {
                    FzfCommand::AddChoice(choice) => {
                        let label = choice.label();
                        writeln!(stdin, "{label}").expect("could not write fzf stdin");
                        choices.insert(label, choice);
                    }
                    FzfCommand::Shutdown => break,
                };
            }
            choices
        });

        Ok(Self {
            thread,
            sender: ChoiceSender { sender, scope },
            command,
        })
    }

    pub fn choice_sender(&self) -> &ChoiceSender<'scope, 'env, T> {
        &self.sender
    }

    pub fn get_selected(self) -> io::Result<Option<T>> {
        let output = self.command.wait_with_output()?;

        self.sender.finish();

        let mut choices = self.thread.join().expect("thread panicked");

        let output = String::from_utf8_lossy(&output.stdout).trim().to_string();

        Ok(choices.remove(&output))
    }
}
