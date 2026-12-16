use super::Site;
use crate::tags::{self, Params};
impl Site {
    pub(super) fn layout(&self, name: &str) -> Result<(&str, Params), &'static str> {
        let mut source = self.templates.get(name).ok_or("Unknown template")?.as_str();
        let mut slots = Params::new();
        if self
            .element_files
            .contains_key(&format!("templates:{name}"))
        {
            return Ok((source, slots));
        }
        for _ in 0..=8 {
            if !source.trim_start().starts_with("[[Extends?") {
                return Ok((source, slots));
            }
            let (tag, tail) = tags::take(&source.trim_start()[2..]).ok_or("Unclosed Extends")?;
            if !tail.trim().is_empty() || tag.len() > 4096 {
                return Err("Extends must be the whole child template");
            }
            let (_, _, mut args) = tags::parse(tag);
            let parent = args.remove("base").ok_or("Missing base template")?;
            if self
                .element_files
                .contains_key(&format!("templates:{parent}"))
            {
                return Err("Use a stored base template");
            }
            source = self.templates.get(&parent).ok_or("Unknown base template")?;
            for (key, value) in args {
                if key.is_empty() || !self.chunks.contains_key(&value) {
                    return Err("Unknown layout override");
                }
                slots.entry(key).or_insert(value);
            }
            if slots.len() > 32 {
                return Err("Layout slot limit");
            }
        }
        Err("Layout cycle or depth above eight")
    }
}
