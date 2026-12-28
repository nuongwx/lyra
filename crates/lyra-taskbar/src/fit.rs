const UNSCALED_DPI: u64 = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub left: i32,
    pub right: i32,
    pub height: i32,
    pub dpi: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Apps,
    Center,
    Tray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wish {
    pub width: u32,
    pub min_width: u32,
    pub margin: u32,
    pub align: Align,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub width: i32,
    pub height: i32,
}

pub fn fit(space: Space, wish: Wish) -> Option<Placement> {
    let scaled = |pixels: u32| {
        i32::try_from(u64::from(pixels) * u64::from(space.dpi) / UNSCALED_DPI).unwrap_or(i32::MAX)
    };
    let margin = scaled(wish.margin);
    let left = space.left.saturating_add(margin);
    let right = space.right.saturating_sub(margin);
    let width = scaled(wish.width).min(right.saturating_sub(left));
    if width <= 0 || width < scaled(wish.min_width) {
        return None;
    }
    let x = match wish.align {
        Align::Apps => left,
        Align::Center => left + (right - left - width) / 2,
        Align::Tray => right - width,
    };
    Some(Placement { x, width, height: space.height })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: Space = Space { left: 1_000, right: 1_500, height: 48, dpi: 96 };
    const WISH: Wish = Wish { width: 300, min_width: 120, margin: 10, align: Align::Tray };

    #[test]
    fn sits_where_asked() {
        let x = |align| fit(SPACE, Wish { align, ..WISH }).expect("fits").x;
        assert_eq!(x(Align::Apps), 1_010);
        assert_eq!(x(Align::Center), 1_100);
        assert_eq!(x(Align::Tray), 1_190);
    }

    #[test]
    fn shrinks_and_then_gives_up() {
        let narrow = Space { left: 1_300, ..SPACE };
        assert_eq!(fit(narrow, WISH), Some(Placement { x: 1_310, width: 180, height: 48 }));
        assert_eq!(fit(Space { left: 1_400, ..SPACE }, WISH), None);
        assert_eq!(fit(Space { left: 1_600, ..SPACE }, WISH), None, "buttons under the tray");
        assert_eq!(fit(Space { left: 1_600, ..SPACE }, Wish { min_width: 0, ..WISH }), None);
    }

    #[test]
    fn scales_with_the_display() {
        let placed = fit(Space { dpi: 144, height: 72, ..SPACE }, WISH).expect("fits");
        assert_eq!(placed, Placement { x: 1_035, width: 450, height: 72 });
    }
}
