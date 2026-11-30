mod support;

fn codegen(source: &str) -> String {
    let program = support::frontend(source).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code
}

#[test]
fn image_load_draw_move_and_filter_defaults_work_from_skadi() {
    let c = codegen(
        r#"
fn transfer(move Image ship) returns Image {
    return move ship
}
new Image original = images.load_rgba8("pixels.rgba", 2, 1) on error { return 1 }
new Image ship = transfer(move original)
Canvas actual = canvas(4, 2)
Canvas expected = canvas(4, 2)
new Color black = color(0, 0, 0, 255)
new Color red = color(255, 0, 0, 255)
new Color blue = color(0, 0, 255, 255)
actual.clear(black)
expected.clear(black)
actual.draw_image(view ship, rect(0.0, 0.0, 4.0, 1.0))
expected.fill_rect(rect(0.0, 0.0, 2.0, 1.0), red)
expected.fill_rect(rect(2.0, 0.0, 2.0, 1.0), blue)
output(actual.checksum() == expected.checksum())

actual.clear(black)
expected.clear(black)
actual.draw_image(view ship, rect(4.0, -1.0, 4.0, 1.0), 90deg, {x=0.0, y=0.0})
expected.pixel({x=3.0,y=0.0}, red)
expected.pixel({x=3.0,y=1.0}, blue)
output(actual.checksum() == expected.checksum())

actual.clear(black)
expected.clear(black)
actual.draw_image(view ship, rect(0.0, 0.0, 4.0, 1.0), ImageFilter.Linear)
expected.pixel({x=0.0,y=0.0}, red)
expected.pixel({x=1.0,y=0.0}, color(191, 0, 64, 255))
expected.pixel({x=2.0,y=0.0}, color(64, 0, 191, 255))
expected.pixel({x=3.0,y=0.0}, blue)
output(actual.checksum() == expected.checksum())

actual.clear(black)
expected.clear(black)
actual.draw_image(view ship, rect(1.0, 0.0, 1.0, 1.0), rect(0.0, 0.0, 4.0, 2.0), 0deg, {x=0.5,y=0.5}, ImageFilter.Linear)
expected.clear(blue)
output(actual.checksum() == expected.checksum())
"#,
    );
    assert!(!c.contains("StretchDIBits"));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        std::fs::write(
            workspace.0.join("pixels.rgba"),
            [255, 0, 0, 255, 0, 0, 255, 255],
        )
        .unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["true", "true", "true", "true"],
        );
    }
}

#[test]
fn raw_image_load_rejects_missing_short_long_and_invalid_dimensions() {
    let c = codegen(
        r#"
fn attempt(Text path, Int width, Int height) returns Bool {
    new Image picture = images.load_rgba8(path, width, height) on error { return false }
    return true
}
output(attempt("missing.rgba", 1, 1))
output(attempt("short.rgba", 1, 1))
output(attempt("long.rgba", 1, 1))
output(attempt("pixel.rgba", 0, 1))
output(attempt("pixel.rgba", 1, 1))
"#,
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    for (path, len) in [("short.rgba", 3), ("long.rgba", 5), ("pixel.rgba", 4)] {
        std::fs::write(workspace.0.join(path), vec![0u8; len]).unwrap();
    }
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["false", "false", "false", "false", "true"],
    );
}

#[test]
fn image_rules_require_explicit_borrow_and_reject_copy_or_use_after_move() {
    let setup = "new Image sprite = images.load_rgba8(\"sprite.rgba\", 1, 1) on error { return 1 }\nCanvas frame = canvas(8,8)\n";
    for suffix in [
        "frame.draw_image(sprite, rect(0,0,1,1))",
        "new Image copy = sprite",
        "new Image next = move sprite\nframe.draw_image(view sprite, rect(0,0,1,1))",
        "frame.draw_image(view sprite, rect(0,0,1,1), 90deg, {x=0.5,y=0.5}, 1)",
    ] {
        assert!(
            support::frontend(&format!("{setup}{suffix}")).is_err(),
            "accepted {suffix}"
        );
    }
    assert!(
        support::frontend("new Image sprite = images.load_rgba8(\"sprite.rgba\", 1, 1)").is_err()
    );
}
