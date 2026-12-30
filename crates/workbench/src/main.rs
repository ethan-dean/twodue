use std::process::ExitCode;
use workbench::environment::{Environment, PORT_BASE_LOCAL, repository_root};
use workbench::{check, mailbox, router_binary};

const USAGE: &str = "usage: ./dev.sh check | up | down";

async fn up(environment: &Environment) -> Result<(), String> {
    if environment.is_running("postgres") {
        return Err("already running, stop it with down".to_owned());
    }
    environment.clear();
    let started = environment.start().await;
    if started.is_err() {
        environment.stop();
        return started;
    }
    println!(
        "GraphQL {}/graphql, WebSocket path /ws",
        environment.url_pure(0)
    );
    println!(
        "Tests   {}/graphql accepts any query",
        environment.open_router_url_pure()
    );
    println!("Email   {}/emails?to=", environment.mailbox_url_pure());
    Ok(())
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let root = repository_root();
    let environment = Environment::new(&root, &root.join(".local"), PORT_BASE_LOCAL);
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments.as_slice() {
        ["check"] if check::run(&root) => ExitCode::SUCCESS,
        ["check"] => ExitCode::FAILURE,
        ["up"] => finish(up(&environment).await),
        ["down"] => {
            environment.stop();
            ExitCode::SUCCESS
        }
        ["router"] => finish(router_binary::ensure(&root).await.map(|path| {
            println!("{}", path.display());
        })),
        ["mailbox", address] => {
            mailbox::serve(address).await;
            ExitCode::SUCCESS
        }
        _ => finish(Err(USAGE.to_owned())),
    }
}
