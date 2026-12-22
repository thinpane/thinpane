//! Checks how views are drawn.
#![cfg(target_os = "linux")]

mod common;

use common::{BLACK, BLUE, GREEN, RED, WHITE, YELLOW, screenshot};

#[test]
fn stacks_views_by_z_index() {
    let picture = screenshot("Stacking", 400, 200);
    // Each box alone, then where they overlap.
    for pair in [0, 200] {
        assert_eq!(picture.pixel(pair + 10, 10), WHITE);
        assert_eq!(picture.pixel(pair + 40, 40), RED);
        assert_eq!(picture.pixel(pair + 140, 140), BLUE);
    }
    assert_eq!(picture.pixel(90, 90), BLUE);
    assert_eq!(picture.pixel(200 + 90, 90), RED);
}

#[test]
fn draws_borders() {
    let picture = screenshot("Borders", 520, 220);
    // The color at a point in one of the views, which are in two rows of five.
    let pixel =
        |index: u32, x, y| picture.pixel(20 + index % 5 * 100 + x, 20 + index / 5 * 100 + y);

    // On every side, up to 10 from the edge.
    for (x, y) in [(40, 9), (70, 40), (40, 70), (9, 40), (0, 0), (79, 79)] {
        assert_eq!(pixel(0, x, y), BLUE, "{x}, {y}");
    }
    assert_eq!(pixel(0, 10, 10), YELLOW);
    assert_eq!(pixel(0, 69, 69), YELLOW);

    // A color for each side, which meet at the corners.
    for index in [1, 2] {
        assert_eq!(pixel(index, 40, 5), RED);
        assert_eq!(pixel(index, 75, 40), GREEN);
        assert_eq!(pixel(index, 40, 75), BLUE);
        assert_eq!(pixel(index, 5, 40), BLACK);
        assert_eq!(pixel(index, 40, 40), YELLOW);
    }
    assert_eq!(pixel(1, 7, 3), RED);
    assert_eq!(pixel(1, 3, 7), BLACK);
    // On either side of where red meets green in the circle.
    assert_eq!(pixel(2, 63, 14), RED);
    assert_eq!(pixel(2, 65, 16), GREEN);
    assert_eq!(pixel(2, 2, 2), WHITE);

    // A width for each side. The color is black by default.
    assert_eq!(pixel(3, 65, 5), BLACK);
    assert_eq!(pixel(3, 5, 75), BLACK);
    assert_eq!(pixel(3, 55, 65), YELLOW);
    assert_eq!(pixel(3, 0, 0), YELLOW);
    // Curves get thinner towards a side with no width.
    assert_eq!(pixel(4, 75, 40), BLACK);
    assert_eq!(pixel(4, 0, 40), YELLOW);
    assert_eq!(pixel(4, 40, 5), BLACK);

    // Each side is five pieces of 16, starting and ending with a dash.
    for (at, color) in [
        (0, BLACK),
        (15, BLACK),
        (17, YELLOW),
        (40, BLACK),
        (79, BLACK),
    ] {
        for (x, y) in [(at, 2), (77, at), (at, 77), (2, at)] {
            assert_eq!(pixel(5, x, y), color, "{x}, {y}");
        }
    }
    assert_eq!(pixel(5, 40, 5), YELLOW);
    // Dots go around the curves.
    let dots = |index, y| {
        let row: Vec<_> = (20..60).map(|x| pixel(index, x, y) == BLACK).collect();
        row.windows(2).filter(|pair| pair[0] != pair[1]).count()
    };
    assert!((7..=9).contains(&dots(6, 2)), "{}", dots(6, 2));
    assert_eq!(pixel(6, 0, 0), WHITE);
    // Only on the bottom.
    assert!((7..=9).contains(&dots(7, 77)), "{}", dots(7, 77));
    assert_eq!(dots(7, 2), 0);

    // Half of blue on yellow, everywhere, also where the sides meet.
    let mixed = pixel(8, 40, 4);
    assert!(mixed != YELLOW && mixed != BLUE);
    for at in [0, 3, 7, 72, 79] {
        assert_eq!(pixel(8, at, at), mixed, "{at}");
    }

    // Dots with a color for each side.
    assert_eq!(pixel(9, 4, 1), RED);
    assert_eq!(pixel(9, 1, 4), BLACK);
    assert_eq!(pixel(9, 78, 75), GREEN);
    assert_eq!(pixel(9, 75, 78), BLUE);
    assert_eq!(pixel(9, 9, 2), YELLOW);
}

#[test]
fn draws_outlines() {
    let picture = screenshot("Outlines", 220, 120);
    // The view, the space around it, the outline, and what's outside.
    for (distance, color) in [(1, WHITE), (4, WHITE), (5, BLUE), (9, BLUE), (10, WHITE)] {
        for (x, y) in [
            (20 - distance, 60),
            (99 + distance, 60),
            (60, 20 - distance),
            (60, 99 + distance),
        ] {
            assert_eq!(picture.pixel(x, y), color, "{x}, {y}");
        }
    }
    assert_eq!(picture.pixel(20, 20), YELLOW);
    assert_eq!(picture.pixel(11, 11), BLUE);

    // Follows the curve, and is dashed.
    assert_eq!(picture.pixel(120, 20), WHITE);
    let row: Vec<_> = (140..180).map(|x| picture.pixel(x, 18)).collect();
    assert!(row.contains(&BLUE) && row.contains(&WHITE), "{row:?}");
}
