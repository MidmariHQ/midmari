//! The treadmills that a person uses. One of them is the default, as long as there is one.

/// The highest speed of a new treadmill in km/h, until the person changes it.
pub const HIGHEST: f64 = 6.0;
/// The longest name, in letters.
const LONGEST: usize = 40;

#[derive(Clone, PartialEq, Debug)]
pub struct Treadmill {
    /// Only valid on this computer.
    pub id: String,
    pub name: String,
    /// The lowest and the highest speed of the belt in km/h. Known after the first connection.
    pub range: Option<(f64, f64)>,
    /// The highest speed that the person allows.
    pub highest: f64,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Treadmills {
    list: Vec<Treadmill>,
    /// The place of the default. Zero is also right for an empty list.
    default: usize,
}

impl Treadmills {
    /// Adds one that is new. The first one is the default. A known one stays as it is.
    pub fn add(&mut self, id: &str, name: &str) {
        if self.get(id).is_none() {
            self.list.push(Treadmill {
                id: id.into(),
                name: tidy(name).unwrap_or_else(|| "Treadmill".into()),
                range: None,
                highest: HIGHEST,
            });
        }
    }

    pub fn list(&self) -> &[Treadmill] {
        &self.list
    }

    pub fn get(&self, id: &str) -> Option<&Treadmill> {
        self.list.iter().find(|t| t.id == id)
    }

    /// The one that a session uses when the person chooses no other.
    pub fn the_default(&self) -> Option<&Treadmill> {
        self.list.get(self.default)
    }

    pub fn is_default(&self, id: &str) -> bool {
        self.the_default().is_some_and(|t| t.id == id)
    }

    pub fn make_default(&mut self, id: &str) {
        if let Some(at) = self.place(id) {
            self.default = at;
        }
    }

    /// Without a word in it, the old name stays.
    pub fn rename(&mut self, id: &str, name: &str) {
        if let (Some(t), Some(name)) = (self.find(id), tidy(name)) {
            t.name = name;
        }
    }

    /// Takes over what the belt can do.
    pub fn learn(&mut self, id: &str, lowest: f64, fastest: f64) {
        if let Some(t) = self.find(id) {
            t.range = Some((lowest, fastest));
            t.highest = t.highest.clamp(lowest, fastest.max(lowest));
        }
    }

    pub fn set_highest(&mut self, id: &str, speed: f64) {
        if let Some(t) = self.find(id) {
            let (lowest, fastest) = t.range.unwrap_or((0.5, 25.0));
            let speed = (speed * 10.0).round() / 10.0;
            t.highest = speed.clamp(lowest, fastest.max(lowest));
        }
    }

    /// When the default goes, the first of the others takes its place.
    pub fn remove(&mut self, id: &str) {
        let Some(at) = self.place(id) else {
            return;
        };
        self.list.remove(at);
        if at == self.default {
            self.default = 0;
        } else if at < self.default {
            self.default -= 1;
        }
    }

    fn place(&self, id: &str) -> Option<usize> {
        self.list.iter().position(|t| t.id == id)
    }

    fn find(&mut self, id: &str) -> Option<&mut Treadmill> {
        self.list.iter_mut().find(|t| t.id == id)
    }
}

fn tidy(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(LONGEST).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three() -> Treadmills {
        let mut all = Treadmills::default();
        for (id, name) in [("a", "Home"), ("b", "Office"), ("c", "Gym")] {
            all.add(id, name);
        }
        all
    }

    fn default_of(all: &Treadmills) -> Option<&str> {
        all.the_default().map(|t| t.id.as_str())
    }

    #[test]
    fn the_first_one_is_the_default_until_a_person_chooses() {
        let mut all = Treadmills::default();
        assert_eq!(default_of(&all), None);
        all.add("a", "Home");
        all.add("b", "Office");
        assert_eq!(default_of(&all), Some("a"));
        all.make_default("b");
        assert!(all.is_default("b") && !all.is_default("a"));
        all.make_default("gone");
        assert_eq!(default_of(&all), Some("b"));
    }

    #[test]
    fn a_known_one_keeps_its_name_and_its_speed() {
        let mut all = three();
        all.rename("a", "  Living room ");
        all.set_highest("a", 4.26);
        all.add("a", "FS-1");
        let home = all.get("a").unwrap();
        assert_eq!((home.name.as_str(), home.highest), ("Living room", 4.3));
        assert_eq!(all.list().len(), 3);
        all.rename("a", "   ");
        assert_eq!(all.get("a").unwrap().name, "Living room");
        all.add("d", "");
        assert_eq!(all.get("d").unwrap().name, "Treadmill");
    }

    #[test]
    fn the_default_stays_when_another_one_goes() {
        for (gone, default) in [("a", "b"), ("c", "b"), ("b", "a")] {
            let mut all = three();
            all.make_default("b");
            all.remove(gone);
            assert_eq!(default_of(&all), Some(default), "without {gone}");
        }
        let mut all = three();
        for id in ["a", "b", "c", "c"] {
            all.remove(id);
        }
        assert_eq!(default_of(&all), None);
        all.add("d", "New");
        assert_eq!(default_of(&all), Some("d"));
    }

    #[test]
    fn the_highest_speed_stays_in_what_the_belt_can_do() {
        let mut all = three();
        all.set_highest("a", 12.0);
        all.learn("a", 1.0, 8.0);
        assert_eq!(all.get("a").unwrap().highest, 8.0);
        all.set_highest("a", 0.2);
        assert_eq!(all.get("a").unwrap().highest, 1.0);
        assert_eq!(all.get("b").unwrap().highest, HIGHEST, "each has its own");
    }
}
