//! Resource writes always start from the committed snapshot, not the editor buffer.
use super::{Page, Site};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
pub struct Request {
    pub version: u64,
    #[serde(flatten)]
    pub operation: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Operation {
    Save {
        page: Box<Page>,
        #[serde(default)]
        allow_rebase: bool,
    },
    Tv {
        ids: Vec<u32>,
        name: String,
        value: Option<String>,
        reset: bool,
    },
    Place {
        id: u32,
        target: u32,
        position: Position,
    },
    Batch {
        ids: Vec<u32>,
        command: Command,
        parent: Option<u32>,
    },
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Before,
    After,
    Inside,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Publish,
    Unpublish,
    Move,
    Trash,
    Restore,
}

impl Site {
    pub fn can_rebase(&self, base: &Site, id: u32) -> bool {
        // Never reinterpret a stale creation as an edit after another tab allocated the ID.
        self.same_elements(base)
            && self
                .pages
                .iter()
                .find(|p| p.id == id)
                .is_some_and(|p| base.pages.iter().any(|q| q == p))
    }

    pub fn apply_resources(&mut self, operation: Operation) -> Result<(), &'static str> {
        match operation {
            Operation::Tv {
                ids,
                name,
                value,
                reset,
            } => {
                let Some(tv) = self.variables.get(&name) else {
                    return Err("Неизвестное поле");
                };
                if ids.is_empty()
                    || ids.len() > 256
                    || reset == value.is_some()
                    || value
                        .as_ref()
                        .is_some_and(|s| s.len().saturating_mul(ids.len()) > 2_000_000)
                {
                    return Err("Проверьте значение и объём изменений");
                }
                let mut pending: HashSet<_> = ids.iter().copied().collect();
                if pending.len() != ids.len() {
                    return Err("Повторяющийся ID");
                }
                for p in &mut self.pages {
                    if !pending.remove(&p.id) {
                        continue;
                    }
                    if p.deleted || (!tv.template.is_empty() && tv.template != p.template) {
                        return Err("Поле неприменимо к выбранной странице");
                    }
                    if let Some(v) = &value {
                        p.fields.insert(name.clone(), v.clone());
                    } else {
                        p.fields.remove(&name);
                    }
                }
                if !pending.is_empty() {
                    return Err("Страница не найдена");
                }
                Ok(())
            }
            Operation::Save { page, .. } => {
                if !self.templates.contains_key(&page.template) {
                    return Err("Сначала сохраните новый шаблон.");
                }
                if page.id != 1 && !self.pages.iter().any(|p| p.id == page.parent && !p.deleted) {
                    return Err("Сначала сохраните или восстановите родителя.");
                }
                if let Some(slot) = self.pages.iter_mut().find(|p| p.id == page.id) {
                    if slot.deleted || page.deleted {
                        return Err("Используйте корзину для удаления и восстановления.");
                    }
                    *slot = *page;
                } else if page.deleted {
                    return Err("Нельзя создать страницу в корзине.");
                } else {
                    self.pages.push(*page)
                }
                Ok(())
            }
            Operation::Place {
                id,
                target,
                position,
            } => self.place(id, target, position),
            Operation::Batch {
                ids,
                command,
                parent,
            } => self.batch(&ids, command, parent),
        }
    }

    fn place(&mut self, id: u32, target: u32, position: Position) -> Result<(), &'static str> {
        if id == target || (target == 1 && position != Position::Inside) {
            return Err("Недопустимая позиция в дереве.");
        }
        let dest = self
            .pages
            .iter()
            .find(|p| p.id == target && !p.deleted)
            .ok_or("Страница назначения не найдена.")?;
        let parent = if position == Position::Inside {
            target
        } else {
            dest.parent
        };
        // Reuse branch validation before changing order; descendants retain their parent IDs.
        self.batch(&[id], Command::Move, Some(parent))?;
        let index = self.pages.iter().position(|p| p.id == id).unwrap();
        let page = self.pages.remove(index);
        let at = match position {
            Position::Inside => {
                (0..self.pages.len())
                    .rev()
                    .find(|&i| {
                        let p = &self.pages[i];
                        p.parent == parent || p.id == parent
                    })
                    .unwrap()
                    + 1
            }
            Position::Before | Position::After => {
                self.pages.iter().position(|p| p.id == target).unwrap()
                    + usize::from(position == Position::After)
            }
        };
        self.pages.insert(at, page);
        Ok(())
    }

    fn batch(
        &mut self,
        ids: &[u32],
        command: Command,
        parent: Option<u32>,
    ) -> Result<(), &'static str> {
        use Command::*;
        let roots: HashSet<_> = ids.iter().copied().collect();
        if ids.is_empty()
            || ids.len() != roots.len()
            || roots.contains(&1)
            || self
                .pages
                .iter()
                .filter(|p| roots.contains(&p.id) && p.deleted == (command == Restore))
                .count()
                != ids.len()
        {
            return Err("Выберите существующие страницы одного статуса, кроме главной.");
        }
        let parent = parent.unwrap_or(0);
        let parents: std::collections::HashMap<_, _> =
            self.pages.iter().map(|p| (p.id, p.parent)).collect();
        // The input snapshot has a validated, acyclic tree.
        let below_selection = |mut id: u32| {
            while let Some(&next) = parents.get(&id) {
                if roots.contains(&id) {
                    return true;
                }
                id = next;
            }
            false
        };
        if command == Move
            && (below_selection(parent) || !self.pages.iter().any(|p| p.id == parent && !p.deleted))
        {
            return Err("Нельзя переместить ветку в себя, её потомка или корзину.");
        }
        if command == Restore
            && self.pages.iter().any(|p| {
                p.deleted
                    && !below_selection(p.id)
                    && self
                        .pages
                        .iter()
                        .any(|q| q.parent == p.id && roots.contains(&q.id))
            })
        {
            return Err("Сначала восстановите родительскую ветку.");
        }
        for i in 0..self.pages.len() {
            let id = self.pages[i].id;
            if !roots.contains(&id) && !(matches!(command, Trash | Restore) && below_selection(id))
            {
                continue;
            }
            let page = &mut self.pages[i];
            match command {
                Publish => page.published = true,
                Unpublish => page.published = false,
                Trash => page.deleted = true,
                Restore => page.deleted = false,
                Move if !below_selection(page.parent) => page.parent = parent,
                Move => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Site {
        serde_json::from_str(include_str!("../../demo.json")).unwrap()
    }
    #[test]
    fn placement_preserves_descendants() {
        let mut s = demo();
        assert!(s.place(3, 4, Position::Before).is_err());
        assert!(s.place(1, 2, Position::Inside).is_err());
        s.place(3, 2, Position::Inside).unwrap();
        assert!(s.find("/about/routes/pines").is_some());
        s.place(3, 2, Position::Before).unwrap();
        assert_eq!(s.pages[1].id, 3);
        s.place(3, 2, Position::After).unwrap();
        assert_eq!(s.pages[2].id, 3);
        s.validate().unwrap();
    }
    #[test]
    fn moves_keep_descendants_and_reject_cycles() {
        let mut s = demo();
        assert!(s.batch(&[3], Command::Move, Some(4)).is_err());
        s.batch(&[3, 4], Command::Move, Some(2)).unwrap();
        s.validate().unwrap();
        assert!(s.find("/about/routes/pines").is_some());
    }
    #[test]
    fn trash_and_restore_whole_branch() {
        let mut s = demo();
        s.batch(&[3], Command::Trash, None).unwrap();
        assert!(s.pages[3].deleted);
        assert!(s.batch(&[4], Command::Restore, None).is_err());
        s.batch(&[3], Command::Restore, None).unwrap();
        assert!(s.find("/routes/pines").is_some());
    }
    #[test]
    fn rebase_requires_same_page_and_elements() {
        let base = demo();
        let mut s = base.clone();
        s.pages[1].title = "Other page".into();
        assert!(s.can_rebase(&base, 1));
        assert!(!s.can_rebase(&base, 2));
        assert!(!s.can_rebase(&base, 99));
        s.templates.insert("Base".into(), "new".into());
        assert!(!s.can_rebase(&base, 1));
    }
}
