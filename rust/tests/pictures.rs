//! Native tests against the sample Degas pictures in `extras/`.

use atari_screen::Screen;
use std::path::PathBuf;

fn picture(name: &str) -> Vec<u8> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("extras");
    for folder in ["demo_pictures", "cycle_demo"] {
        if let Ok(data) = std::fs::read(root.join(folder).join(name)) {
            return data;
        }
    }
    panic!("missing sample picture {}", name);
}

#[test]
fn sample_pictures_decode() {
    for (name, mode) in [("hello.pi1", 0), ("SAD2.PI2", 1), ("MONOMNTl.PI3", 2), ("SENIOR1.PC1", 0), ("CYCLE.PC1", 0)] {
        let mut s = Screen::new(0);
        s.extract_degas_elite(&picture(name)).unwrap_or_else(|e| panic!("{}: {}", name, e));
        assert_eq!(s.mode.number, mode, "{}", name);
        assert!(s.memory.iter().any(|&w| w != 0), "{} decoded to a blank screen", name);
        assert_eq!(s.render().len(), s.mode.pixels());
    }
}

#[test]
fn uncompressed_matches_file_bytes() {
    let data = picture("hello.pi1");
    let mut s = Screen::new(0);
    s.extract_degas_elite(&data).unwrap();
    assert_eq!(s.memory[0], u16::from_be_bytes([data[34], data[35]]));
    assert_eq!(s.memory[15999], u16::from_be_bytes([data[34 + 31998], data[34 + 31999]]));
}

#[test]
fn cycle_picture_has_cycles_that_rotate() {
    let mut s = Screen::new(0);
    s.extract_degas_elite(&picture("CYCLE.PC1")).unwrap();
    assert_eq!(s.cycles.list.len(), 4);
    let id = s.cycles.list.iter().position(|c| c.direction != 0 && c.left_colour < c.right_colour).expect("an active cycle") as i32;
    let original = s.palette.pixels.clone();
    assert!(s.cycles.start(id, &mut s.palette));
    let len = s.cycles.list[id as usize].length();
    for _ in 0..len {
        s.cycles.next(id, &mut s.palette);
    }
    assert_eq!(s.palette.pixels, original);
    s.cycles.next(id, &mut s.palette);
    assert!(s.cycles.stop(id, &mut s.palette));
    assert_eq!(s.palette.pixels, original);
}

#[test]
fn files_without_cycles_clear_them() {
    // A file with no cycle block: the planar data ends exactly at the end of the file
    let mut data = picture("hello.pi1");
    data.truncate(34 + 32000);
    let mut s = Screen::new(0);
    s.extract_degas_elite(&picture("CYCLE.PC1")).unwrap();
    assert_eq!(s.cycles.list.len(), 4);
    s.extract_degas_elite(&data).unwrap();
    assert!(s.cycles.list.is_empty(), "old cycles were kept");
    assert!(!s.cycles.start(0, &mut s.palette));
}

#[test]
fn truncated_pictures_are_errors_not_panics() {
    for name in ["hello.pi1", "SENIOR1.PC1"] {
        let data = picture(name);
        for cut in [0, 1, 20, 40, data.len() / 2] {
            let mut s = Screen::new(0);
            assert!(s.extract_degas_elite(&data[..cut]).is_err(), "{} cut at {}", name, cut);
        }
    }
}
