//! rimalcord: Unindent, like Vencord's. Code you paste into ``` blocks often keeps the indentation of the file it
//! came from; this takes the shared indentation off before the message is sent.

use std::cell::RefCell;

use exports::sunbird::plugin::messages_handler;
use sunbird::plugin::{
   messages::{
      SendHook,
      hook_send,
   },
   types::Place,
};

thread_local! {
   static HOOK: RefCell<Option<SendHook>> = const { RefCell::new(None) };
}

/// The code block's lines with the indentation they all share taken off (tabs count as one step, like spaces).
fn dedent(code: &str) -> String {
   let indent = code
      .lines()
      .filter(|line| !line.trim().is_empty())
      .map(|line| line.len() - line.trim_start_matches([' ', '\t']).len())
      .min()
      .unwrap_or(0);
   if indent == 0 {
      return code.to_owned();
   }
   code
      .split('\n')
      .map(|line| if line.trim().is_empty() { line.trim_start_matches([' ', '\t']) } else { &line[indent..] })
      .collect::<Vec<_>>()
      .join("\n")
}

/// Every ``` block in `text` dedented; text outside the blocks stays as it is.
pub fn unindent(text: &str) -> String {
   let mut out = String::with_capacity(text.len());
   let mut rest = text;
   while let Some(open) = rest.find("```") {
      out.push_str(&rest[..open]);
      let after = &rest[open + 3..];
      let Some(close) = after.find("```") else {
         out.push_str(&rest[open..]);
         return out;
      };
      let block = &after[..close];
      // the language name stays on the first line
      let (head, body) = block.split_once('\n').unwrap_or(("", block));
      out.push_str("```");
      if block.contains('\n') {
         out.push_str(head);
         out.push('\n');
         out.push_str(&dedent(body));
      } else {
         out.push_str(block);
      }
      out.push_str("```");
      rest = &after[close + 3..];
   }
   out.push_str(rest);
   out
}

struct Unindent;

#[sunbird_sdk::plugin(
   grants: [messages],
   description: "Removes the extra indentation from code blocks you send, like Vencord's Unindent",
   version: "0.1.0",
   author: "Rimals",
)]
impl Plugin for Unindent {
   async fn init() -> Result<(), String> {
      HOOK.set(Some(hook_send(0)));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> messages_handler::Verdict {
      if !text.contains("```") {
         return messages_handler::Verdict::Keep;
      }
      let fixed = unindent(&text);
      if fixed == text { messages_handler::Verdict::Keep } else { messages_handler::Verdict::Replace(fixed) }
   }
}

#[cfg(test)]
mod tests {
   #[test]
   fn takes_the_shared_indent_off() {
      let text = "look:\n```rs\n    fn a() {\n        b();\n    }\n```\nok";
      assert_eq!(super::unindent(text), "look:\n```rs\nfn a() {\n    b();\n}\n```\nok");
      assert_eq!(super::unindent("no code"), "no code");
      assert_eq!(super::unindent("`one` ```inline```"), "`one` ```inline```");
   }
}
