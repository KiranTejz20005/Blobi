//! Port of `shared/agentBridge.ts`: the hook reply shapes Claude Code expects.
//!
//! * PreToolUse AskUserQuestion: `hookSpecificOutput.permissionDecision` + `updatedInput.answers`.
//! * PermissionRequest: `hookSpecificOutput.decision.behavior` + `updatedInput.answers`.
use serde_json::{json, Map, Value};

pub fn build_answer_reply(
    event_name: &str,
    allow: bool,
    input: Option<&Value>,
    answers: &Map<String, Value>,
    text_fallback: Option<&str>,
) -> Value {
    let mut merged: Map<String, Value> = input
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if !answers.is_empty() {
        merged.insert("answers".into(), Value::Object(answers.clone()));
    }
    if let Some(t) = text_fallback.filter(|t| !t.is_empty()) {
        merged.insert("answer".into(), json!(t));
        merged.insert("prompt".into(), json!(t));
    }

    if event_name == "PreToolUse" {
        return if allow {
            json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow", "updatedInput": merged}})
        } else {
            json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny"}})
        };
    }
    if allow {
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow", "updatedInput": merged}}})
    } else {
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "deny", "message": "Denied from Blobi"}}})
    }
}

#[cfg(test)]
mod tests {
    //! Port of tests/claude_hooks_bridge.test.ts.
    use super::*;

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn pre_tool_use_answer_has_permission_decision_and_updated_input_answers() {
        let input = json!({"questions": [{"question": "What do you mean by auth?", "options": [{"label": "OAuth"}, {"label": "JWT"}]}]});
        let answers = map(json!({"What do you mean by auth?": "OAuth"}));
        let reply = build_answer_reply("PreToolUse", true, Some(&input), &answers, Some("OAuth"));
        assert_eq!(
            reply,
            json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow", "updatedInput": {
                "questions": input["questions"], "answers": {"What do you mean by auth?": "OAuth"}, "answer": "OAuth", "prompt": "OAuth"}}})
        );
    }

    #[test]
    fn pre_tool_use_denial_is_permission_decision_deny() {
        let input = json!({"tool": "Bash", "command": "rm -rf /"});
        let reply = build_answer_reply("PreToolUse", false, Some(&input), &Map::new(), None);
        assert_eq!(
            reply,
            json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny"}})
        );
    }

    #[test]
    fn permission_request_answer_has_behavior_and_updated_input() {
        let input = json!({"questions": [{"question": "Which screen should I build?", "options": [{"label": "Mobile"}, {"label": "Desktop"}]}]});
        let answers = map(json!({"Which screen should I build?": "Mobile"}));
        let reply = build_answer_reply(
            "PermissionRequest",
            true,
            Some(&input),
            &answers,
            Some("Mobile"),
        );
        assert_eq!(
            reply,
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow", "updatedInput": {
                "questions": input["questions"], "answers": {"Which screen should I build?": "Mobile"}, "answer": "Mobile", "prompt": "Mobile"}}}})
        );
    }

    #[test]
    fn permission_request_denial_has_behavior_deny_and_message() {
        let reply = build_answer_reply(
            "PermissionRequest",
            false,
            Some(&json!({})),
            &Map::new(),
            None,
        );
        assert_eq!(
            reply,
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "deny", "message": "Denied from Blobi"}}})
        );
    }

    #[test]
    fn multi_select_array_answers_are_preserved() {
        let input = json!({"questions": [{"question": "Select items", "multiSelect": true}]});
        let answers = map(json!({"Select items": ["Item A", "Item B"]}));
        let reply = build_answer_reply("PreToolUse", true, Some(&input), &answers, None);
        assert_eq!(
            reply["hookSpecificOutput"]["updatedInput"]["answers"],
            json!({"Select items": ["Item A", "Item B"]})
        );
    }
}
