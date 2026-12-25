use windows::core::Result;

use crate::{
    domain::{
        assembly::{Assembly, Seam},
        geometry::{Point, Rect, Scale},
        joint::Joint,
        paper::paper_color,
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{ChromeCanvas, Dashes, Tint},
        frame::Frame,
    },
};

const TEAR_LENGTH: f32 = 20.8;
const TEAR_EDGE: (f32, Color) = (7.2, Color { red: 0xA9, green: 0xB1, blue: 0xBF });
const TEAR_PAPER: (f32, Color) = (4.8, Color { red: 0xDF, green: 0xE3, blue: 0xEA });
const DASHED_BED: i32 = 5;
const DASH: Dashes = Dashes { width: 2.0, length: 7.6 };
const DASH_INK: Color = Color { red: 0x7C, green: 0x85, blue: 0x96 };
const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };

pub struct Composition {
    original: Frame,
    added: Vec<Frame>,
    as_it_came: Assembly,
    assembly: Assembly,
    composed: Option<Frame>,
    kept: Option<(Assembly, usize)>,
    paper_color: u32,
    scale: Scale,
}

impl Composition {
    pub fn of(original: Frame, paper_color: u32, scale: Scale) -> Composition {
        Composition {
            original,
            added: Vec::new(),
            as_it_came: Assembly::default(),
            assembly: Assembly::default(),
            composed: None,
            kept: None,
            paper_color,
            scale,
        }
    }

    pub fn start_as(&mut self, assembly: &Assembly) {
        (self.as_it_came, self.assembly) = (assembly.clone(), assembly.clone());
    }

    pub fn add(&mut self, picture: Frame) -> usize {
        self.added.push(picture);

        self.added.len()
    }

    pub fn drop_the_newest(&mut self) {
        self.added.pop();
    }

    pub fn keep_as_shown(&mut self) -> Result<usize> {
        let kept = self.kept.as_ref().filter(|(assembly, _)| *assembly == self.assembly);

        if let Some((_, source)) = kept {
            return Ok(*source);
        }

        let shown = self.picture().region(self.picture().bounds())?;
        let source = self.add(shown);
        self.kept = Some((self.assembly.clone(), source));

        Ok(source)
    }

    pub fn source(&self, index: usize) -> &Frame {
        index.checked_sub(1).and_then(|index| self.added.get(index)).unwrap_or(&self.original)
    }

    pub fn picture(&self) -> &Frame {
        self.composed.as_ref().unwrap_or(&self.original)
    }

    pub fn uncut_picture(&self) -> Result<Frame> {
        if self.assembly.has_cuts() {
            return self.compose(&self.assembly.uncut());
        }

        self.picture().region(self.picture().bounds())
    }

    pub fn into_picture(self) -> Frame {
        self.composed.unwrap_or(self.original)
    }

    pub fn paper_color(&self) -> u32 {
        self.paper_color
    }

    pub fn follow(&mut self, assembly: &Assembly) -> Result<bool> {
        let is_the_same = assembly.shows_the_same_as(&self.assembly);
        self.assembly = assembly.clone();

        if is_the_same {
            return Ok(false);
        }

        self.paper_color = self.color_around(assembly.joint());
        self.composed = (!assembly.shows_the_same_as(&self.as_it_came)).then(|| self.compose(assembly)).transpose()?;

        Ok(true)
    }

    fn color_around(&self, joint: &Joint) -> u32 {
        let first = joint.pieces().first().map_or(&self.original, |piece| self.source(piece.source));

        paper_color(first.pixels(), first.size()).unwrap_or(self.paper_color)
    }

    fn compose(&self, assembly: &Assembly) -> Result<Frame> {
        if !assembly.has_cuts() {
            return self.join(assembly.joint());
        }

        if assembly.joint().is_alone() && self.is_whole(assembly.joint()) {
            return self.cut(self.source(assembly.joint().pieces()[0].source), assembly);
        }

        self.cut(&self.join(assembly.joint())?, assembly)
    }

    fn is_whole(&self, joint: &Joint) -> bool {
        joint.pieces().iter().all(|piece| piece.from == self.source(piece.source).bounds())
    }

    fn join(&self, joint: &Joint) -> Result<Frame> {
        let laid = joint.laid();
        let mut joined = Frame::blank(laid.size)?;
        let spots: Vec<Rect> = laid.spots.iter().map(|(_, spot)| *spot).collect();

        for band in joined.bounds().without(&spots) {
            joined.fill(band, Point::default(), self.paper_color);
        }

        for (piece, spot) in laid.spots {
            let source = self.source(piece.source);

            if piece.from.size() == spot.size() {
                let shift = piece.from.origin().translated(spot.origin().opposite());
                joined.copy_area(source, piece.from, shift, std::convert::identity);
                continue;
            }

            joined.stretch(source, piece.from, spot);
        }

        Ok(joined)
    }

    fn cut(&self, whole: &Frame, assembly: &Assembly) -> Result<Frame> {
        let mut cut = Frame::blank(assembly.size())?;

        for (strip, top) in assembly.kept_strips() {
            let shift = Point { x: 0, y: strip.top - top };
            cut.copy_area(whole, strip.across(whole.bounds()), shift, std::convert::identity);
        }

        let page = cut.bounds();
        let inner = assembly.seams().into_iter().map(|(row, _)| row).filter(|row| (1..page.bottom).contains(row));
        let mut canvas = ChromeCanvas::new(&mut cut, Point::default());
        inner.for_each(|row| self.mark(&mut canvas, assembly.seam(), Rect { top: row, bottom: row, ..page }));

        Ok(cut)
    }

    fn mark(&self, canvas: &mut ChromeCanvas, seam: Seam, line: Rect) {
        match seam {
            Seam::Bare => {}
            Seam::Torn => {
                for (width, color) in [TEAR_EDGE, TEAR_PAPER] {
                    canvas.wave(line, Tint::opaque(color), self.scaled(Dashes { width, length: TEAR_LENGTH }));
                }
            }
            Seam::Dashed => {
                let bed = self.scale.px(DASHED_BED);
                let bed = Rect {
                    top: line.top - bed / 2,
                    bottom: line.top - bed / 2 + bed,
                    ..line
                };
                let end = Point { x: line.right - bed.height(), y: line.top };
                canvas.fill_rounded(bed, 0.0, Tint::opaque(WHITE));
                let start = Point { x: line.left + bed.height(), y: line.top };
                canvas.line_dashed(start, end, Tint::opaque(DASH_INK), self.scaled(DASH));
            }
        }
    }

    fn scaled(&self, dashes: Dashes) -> Dashes {
        Dashes {
            width: self.scale.exact_px(dashes.width),
            length: self.scale.exact_px(dashes.length),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        assembly::Strip,
        geometry::Size,
        joint::{Arrangement, Piece},
        shapes::Measure,
    };

    const PAGE: Size = Size { width: 60, height: 90 };
    const PLAIN: Scale = Scale::from_dpi(96);
    const NO_TEXT: Measure<'static> = &|_, _| Size { width: 0, height: 0 };

    fn striped() -> Frame {
        let mut page = Frame::blank(PAGE).unwrap();

        for (row, color) in [0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF].into_iter().enumerate() {
            let top = row as i32 * 30;
            page.fill(Rect { left: 0, top, right: 60, bottom: top + 30 }, Point::default(), color);
        }

        page
    }

    fn whole() -> Assembly {
        Assembly::of(Joint::of(Piece {
            from: Rect::sized(Point::default(), PAGE),
            ..Piece::default()
        }))
    }

    fn started() -> Composition {
        let mut composition = Composition::of(striped(), 0xFFFF_FFFF, PLAIN);
        composition.start_as(&whole());

        composition
    }

    fn without_the_middle(seam: Seam) -> Assembly {
        let taken = whole().without(Strip { top: 30, bottom: 60 }, &[], NO_TEXT);

        taken.unwrap().assembly.marked_with(seam)
    }

    fn row_colors(picture: &Frame) -> Vec<u32> {
        let mut colors: Vec<u32> = picture.pixels().iter().step_by(picture.size().width as usize).copied().collect();
        colors.dedup();

        colors
    }

    #[test]
    fn the_uncut_picture_has_the_strip_that_was_taken_out() {
        let mut composition = started();
        composition.follow(&without_the_middle(Seam::Bare)).unwrap();

        assert_eq!(row_colors(&composition.uncut_picture().unwrap()), row_colors(&striped()));
        assert_eq!(composition.picture().size(), Size { width: 60, height: 60 });
    }

    #[test]
    fn a_strip_out_brings_its_neighbors_together_and_undoing_shows_the_original_with_no_copy() {
        let mut composition = started();

        assert!(composition.follow(&without_the_middle(Seam::Bare)).unwrap());
        assert_eq!(composition.picture().size(), Size { width: 60, height: 60 });
        assert_eq!(row_colors(composition.picture()), [0xFFFF_0000, 0xFF00_00FF]);
        assert!(composition.follow(&whole()).unwrap());
        assert!(composition.composed.is_none());
        assert!(!composition.follow(&whole()).unwrap());
        assert_eq!(composition.into_picture().size(), PAGE);
    }

    #[test]
    fn the_mark_of_the_seam_is_part_of_the_picture_only_where_two_pieces_meet() {
        for seam in [Seam::Torn, Seam::Dashed] {
            let mut composition = started();
            composition.follow(&without_the_middle(seam)).unwrap();
            let marked = row_colors(composition.picture());
            let top = whole().without(Strip { top: 0, bottom: 30 }, &[], NO_TEXT).unwrap().assembly.marked_with(seam);
            composition.follow(&top).unwrap();

            assert!(marked.len() > 2, "{seam:?}");
            assert_eq!(row_colors(composition.picture()), [0xFF00_FF00, 0xFF00_00FF]);
        }
    }

    #[test]
    fn joined_captures_stand_apart_on_the_color_of_the_first_one() {
        let mut composition = started();
        let mut other = Frame::blank(Size { width: 40, height: 90 }).unwrap();
        other.fill(other.bounds(), Point::default(), 0xFF12_3456);
        let added = Piece {
            source: composition.add(other),
            tile: 1,
            from: Rect { left: 0, top: 0, right: 40, bottom: 90 },
        };
        let joint = whole().joint().with(added).arranged(Arrangement::Row).spaced(10);
        composition.follow(&Assembly::of(joint)).unwrap();
        let first_row: Vec<u32> = composition.picture().pixels()[..110].to_vec();

        assert_eq!(composition.picture().size(), Size { width: 110, height: 90 });
        assert_eq!([first_row[0], first_row[65], first_row[70]], [0xFFFF_0000, composition.paper_color(), 0xFF12_3456]);
    }
}
