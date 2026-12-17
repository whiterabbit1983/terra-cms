use super::*;
use std::io::{IsTerminal, Write};
fn ask(prompt: &str, default: &str) -> Result<String> {
    eprint!("{prompt} [{default}]: ");
    std::io::stderr().flush()?;
    let mut s = String::new();
    ensure!(std::io::stdin().read_line(&mut s)? > 0, "Cancelled");
    Ok(if s.trim().is_empty() {
        default
    } else {
        s.trim()
    }
    .to_owned())
}
pub(super) async fn run(opts: &Options, a: &V) -> Result<V> {
    ensure!(
        std::io::stdin().is_terminal(),
        "Use terra new for non-interactive setup"
    );
    let dir = if let Some(d) = a["directory"].as_str() {
        d.to_owned()
    } else {
        ask("Project folder / Каталог", "my-site")?
    };
    let starter = ask(
        "Starter / Сайт (blank, demo, studio, club, walks, business, blog, catalog, portfolio)",
        "blank",
    )?;
    let lang = ask("Language / Язык (en, ru)", "en")?;
    let title = ask(
        "Title / Название",
        if lang == "ru" {
            "Мой сайт"
        } else {
            "My website"
        },
    )?;
    let agents = ask("Agents / Агенты (comma separated, optional)", "")?;
    starter::run(
        opts,
        "new",
        &json!({"directory":dir,"title":title,"language":lang,"starter":starter,"agent":agents}),
    )
    .await
}
