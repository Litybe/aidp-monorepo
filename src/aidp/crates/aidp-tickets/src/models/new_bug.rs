/// What the bug issue to raise says, and under which parent.
#[derive(Debug, Clone, Copy)]
pub struct NewBug<'a> {
    pub parent_key: &'a str,
    pub base: &'a str,
    pub summary: &'a str,
    pub written: &'a str,
    pub report: &'a str,
}
