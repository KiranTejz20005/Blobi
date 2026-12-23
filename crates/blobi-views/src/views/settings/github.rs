//! The GitHub widgets' setup (`sections/GitHubOptions.tsx`). The token only goes in: this page
//! hears whether one is saved and whose it is, never the token itself.
use super::controls::{card, pill, row, Disclosure, Tone};
use super::fields::TextField;
use crate::data::{feeds::GitHubPulse, read};
use crate::views::widgets::developer::git_mark;
use blobi_ui::ui::*;
use serde_json::json;
use std::rc::Rc;

#[derive(Clone, Default)]
struct Account {
    /// None until asked.
    token: Option<bool>,
    login: Option<String>,
    failed: bool,
    repo: String,
}

/// The folder's own name.
fn folder(path: &str) -> &str {
    path.split(['\\', '/']).rfind(|p| !p.is_empty()).unwrap_or_default()
}

pub fn github(cx: &Cx) -> Node {
    let cx = &cx.scope("GitHubOptions");
    let (app, account, saved) = (cx.app(), cx.state(Account::default), cx.state(|| 0));
    let refresh: Rc<dyn Fn()> = Rc::new({
        let (app, account) = (app.clone(), account.clone());
        move || {
            let (at, who) = (app.clone(), account.clone());
            app.ask("github:has-token", vec![], move |v| {
                let has = v == true;
                who.update(|a| {
                    a.token = Some(has);
                    if !has {
                        (a.login, a.failed) = (None, false);
                    }
                });
                if has {
                    // Who the token belongs to, which is also how a wrong one shows up.
                    at.ask("github:get-pulse", vec![], move |v| {
                        let pulse = read::<GitHubPulse>(&v).unwrap_or_default();
                        who.update(|a| (a.login, a.failed) = (pulse.login, pulse.failed));
                    });
                }
            });
            let repo = account.clone();
            app.ask("github:get-repo-path", vec![], move |v| repo.update(|a| a.repo = read(&v).unwrap_or_default()));
        }
    });
    cx.effect((), {
        let refresh = refresh.clone();
        move || refresh()
    });
    let set_token = {
        let (app, refresh, saved) = (app.clone(), refresh.clone(), saved.clone());
        move |token: &str| {
            let (refresh, saved) = (refresh.clone(), saved.clone());
            app.ask("github:set-token", vec![json!(token)], move |_| {
                saved.update(|n| *n += 1);
                refresh();
            });
        }
    };
    let a = account.get();
    let has = a.token == Some(true);
    let status = match (a.token, a.failed, &a.login) {
        (None, ..) => String::new(),
        (Some(false), ..) => "Add a token".into(),
        (_, true, _) => "Can't connect".into(),
        (_, _, Some(login)) => format!("@{login}"),
        _ => "Token saved".into(),
    };
    Disclosure { id: "opt-github", title: "GitHub", icon: git_mark(), tint: "bg-[#3a3a3e]", status, todo: a.token == Some(false) || a.failed }.view(cx, |cx| {
        let detail = match (has, a.failed) {
            (false, _) => "Needed for the GitHub and Contributions widgets",
            (_, true) => "GitHub didn't accept it. Paste a new one.",
            _ => "Saved. Paste a new one to replace it.",
        };
        // Starts empty again after saving.
        let field = TextField { label: "GitHub token", value: "", placeholder: "ghp_… or github_pat_…", password: true, max: None, class: "w-full" }.view(&cx.scope(format!("token {}", saved.get())), {
            let set = set_token.clone();
            move |v| {
                if !v.trim().is_empty() {
                    set(v.trim());
                }
            }
        });
        let repo = |channel: &'static str, label: &str| {
            let (app, account) = (app.clone(), account.clone());
            pill(label, Tone::Plain, false, move || {
                let account = account.clone();
                app.ask(channel, vec![], move |v| {
                    let picked = read::<String>(&v).filter(|p| !p.is_empty());
                    if channel == "github:clear-repo" || picked.is_some() {
                        account.update(|a| a.repo = picked.unwrap_or_default());
                    }
                });
            })
        };
        let open = app.clone();
        group()
            .child(card(
                Some("Create a token on github.com (a classic token with the repo and read:user scopes, or a fine-grained one that can read your repositories and pull requests). It is stored on this PC and only ever sent to api.github.com, and only while a GitHub widget is on."),
                vec![
                    row("Token")
                        .detail(detail)
                        .below(div("flex w-full items-center gap-2").child(field.key(saved.get())).child(has.then(|| {
                            let set = set_token.clone();
                            pill("Remove", Tone::Danger, false, move || set(""))
                        })))
                        .view(cx, nothing()),
                    row("Create a token")
                        .detail("Opens github.com/settings/tokens")
                        .view(cx, pill("Open", Tone::Plain, false, move || open.invoke("github:open-url", vec![json!("https://github.com/settings/tokens")]))),
                ],
            ))
            .child(card(
                Some("The Local Git widget reads this folder's branch, changes and last commit. It stays on this PC."),
                row("Local repository").detail(if a.repo.is_empty() { "None chosen" } else { folder(&a.repo) }.to_string()).view(
                    cx,
                    span("flex shrink-0 gap-1.5")
                        .child(repo("github:pick-repo", if a.repo.is_empty() { "Choose" } else { "Change" }))
                        .child((!a.repo.is_empty()).then(|| repo("github:clear-repo", "Clear"))),
                ),
            ))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_goes_by_its_last_part() {
        assert_eq!([super::folder("C:\\Sample\\app\\"), super::folder("/home/me/site"), super::folder("")], ["app", "site", ""]);
    }
}
