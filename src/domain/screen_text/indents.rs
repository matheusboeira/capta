pub const TAB: &str = "\t";

const SMALLEST_INDENT: i32 = 2;

pub struct Line {
    pub indent: i32,
    pub text: String,
}

pub struct Indents {
    first: i32,
    step: i32,
}

impl Line {
    fn is_blank(&self) -> bool {
        self.text.is_empty()
    }
}

impl Indents {
    pub fn of(lines: &[Line]) -> Indents {
        let indents: Vec<i32> = lines.iter().filter(|line| !line.is_blank()).map(|line| line.indent).collect();
        let mut steps: Vec<i32> = indents.windows(2).map(|pair| (pair[1] - pair[0]).abs()).collect();
        steps.retain(|step| *step >= SMALLEST_INDENT);
        steps.sort_unstable();
        let repeated = steps.windows(2).find(|pair| pair[0] == pair[1]).map(|pair| pair[0]);

        Indents {
            first: indents.into_iter().min().unwrap_or(0),
            step: repeated.or(steps.first().copied()).unwrap_or(i32::MAX),
        }
    }

    pub fn with_tabs(&self, line: &Line) -> String {
        if line.is_blank() {
            return String::new();
        }

        let indent = line.indent - self.first;

        TAB.repeat((indent / self.step) as usize) + &" ".repeat((indent % self.step) as usize) + &line.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_tabs(indents: &[i32]) -> Vec<String> {
        let lines: Vec<Line> = indents.iter().map(|indent| Line { indent: *indent, text: "x".to_owned() }).collect();
        let indents = Indents::of(&lines);

        lines.iter().map(|line| indents.with_tabs(line)).collect()
    }

    #[test]
    fn each_level_is_one_tab_whatever_its_width_on_the_screen() {
        assert_eq!(with_tabs(&[4, 8, 12, 8, 4]), ["x", "\tx", "\t\tx", "\tx", "x"]);
        assert_eq!(with_tabs(&[0, 2, 4, 2, 0]), ["x", "\tx", "\t\tx", "\tx", "x"]);
        assert_eq!(with_tabs(&[0, 4]), ["x", "\tx"]);
    }

    #[test]
    fn what_does_not_complete_a_level_stays_in_spaces() {
        assert_eq!(with_tabs(&[0, 4, 8, 15, 8]), ["x", "\tx", "\t\tx", "\t\t\t   x", "\t\tx"]);
        assert_eq!(with_tabs(&[0, 1, 1]), ["x", " x", " x"]);
    }

    #[test]
    fn a_blank_line_stays_empty() {
        let blank = Line { indent: 0, text: String::new() };

        assert_eq!(Indents::of(&[]).with_tabs(&blank), "");
    }
}
