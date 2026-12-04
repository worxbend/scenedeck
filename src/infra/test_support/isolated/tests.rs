use super::*;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("panic payload was not a string")
}

#[test]
fn isolated_test_path_names_the_enclosing_test_fn() {
    assert_eq!(
        isolated_test!().filter,
        "infra::test_support::isolated::tests::isolated_test_path_names_the_enclosing_test_fn"
    );
}

#[test]
fn the_child_runs_this_test_with_its_own_environment() {
    let isolated = isolated_test!();
    if !isolated.is_child() {
        isolated
            .env("SCENEDECK_ISOLATED_PROBE", "child only")
            .run_child();
        return;
    }
    assert_eq!(
        std::env::var("SCENEDECK_ISOLATED_PROBE").as_deref(),
        Ok("child only")
    );
}

#[test]
fn a_child_that_matches_no_test_fails_the_parent() {
    let stale = IsolatedTest::new("scenedeck::infra::test_support::isolated::tests::renamed_away");
    let payload = std::panic::catch_unwind(|| stale.run_child())
        .expect_err("a filter that matches no test must fail");
    let message = panic_message(payload.as_ref());
    assert!(message.contains("Some(0) passed, expected 1"), "{message}");
}

#[test]
fn a_failing_child_fails_the_parent_with_its_output() {
    let isolated = isolated_test!();
    if isolated.is_child() {
        panic!("the child's own failure");
    }
    let payload = std::panic::catch_unwind(|| isolated.run_child())
        .expect_err("a failing child must fail the parent");
    let message = panic_message(payload.as_ref());
    assert!(message.contains("the child's own failure"), "{message}");
}

#[test]
fn a_hung_child_fails_when_its_timeout_passes() {
    let isolated = isolated_test!();
    if isolated.is_child() {
        std::thread::sleep(Duration::from_secs(30));
        return;
    }
    let bounded = isolated.timeout(Duration::from_millis(200));
    let payload = std::panic::catch_unwind(|| bounded.run_child())
        .expect_err("a child past its timeout must fail");
    assert!(panic_message(payload.as_ref()).contains("timed out"));
}

/// A pipe buffers 64 KiB, so a child that writes more than that to a pipe
/// nobody reads blocks until the timeout kills it.
#[test]
fn a_child_that_floods_stderr_finishes() {
    let isolated = isolated_test!();
    if !isolated.is_child() {
        isolated.run_child();
        return;
    }
    std::io::Write::write_all(&mut std::io::stderr(), &vec![b'.'; 1 << 20])
        .expect("write 1 MiB to stderr");
}

#[test]
fn the_umask_applies_to_the_child_only() {
    let isolated = isolated_test!();
    if !isolated.is_child() {
        isolated.umask(0o027).run_child();
        return;
    }
    let output = Command::new("sh")
        .args(["-c", "umask"])
        .output()
        .expect("run umask");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "0027");
}

#[test]
#[should_panic(expected = "must be declared inside a test fn")]
fn enclosing_fn_path_rejects_a_bare_name() {
    enclosing_fn_path("isolated_test_anchor");
}

#[test]
fn libtest_filter_strips_the_crate_segment() {
    assert_eq!(
        libtest_filter("scenedeck::ui::tests::native_example"),
        "ui::tests::native_example"
    );
}

#[test]
#[should_panic(expected = "must be crate::module::function")]
fn libtest_filter_rejects_a_bare_name() {
    libtest_filter("native_example");
}

#[test]
#[should_panic(expected = "must include a module and function")]
fn libtest_filter_rejects_a_path_without_a_module() {
    libtest_filter("scenedeck::native_example");
}

#[test]
fn passed_count_reads_the_last_libtest_summary() {
    let summary = |passed: u32| {
        format!(
            "test result: ok. {passed} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s"
        )
    };
    assert_eq!(passed_count(&summary(0)), Some(0));
    assert_eq!(passed_count(&summary(1)), Some(1));
    assert_eq!(passed_count(&summary(11)), Some(11));
    assert_eq!(
        passed_count(&format!("{}\n{}", summary(1), summary(11))),
        Some(11)
    );
    assert_eq!(passed_count("1 passed without a summary"), None);
}
