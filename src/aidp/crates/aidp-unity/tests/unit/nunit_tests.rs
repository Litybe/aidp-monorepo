use super::*;

const SAMPLE: &str = r#"<test-run>
<test-case id="1" name="Alpha" fullname="Game.Tests.Alpha" result="Passed" />
<test-case id="2" name="Beta" fullname="Game.Tests.Beta(&quot;x&quot;,&lt;1&gt;)&amp;" result="Failed">
<failure><message>boom</message></failure></test-case>
<test-case id="3" name="Gamma" fullname="Game.Tests.Gamma" result="Skipped" label="Ignored" />
<test-case id="4" name="Delta" fullname="Game.Tests.Delta" result="Failed" label="Error" />
<test-case id="5" name="Epsilon" result="Failed" />
</test-run>"#;
const EXPECTED_TOTAL: u64 = 5;
const EXPECTED_PASSED: u64 = 1;
const EXPECTED_SKIPPED: u64 = 1;
const ESCAPED_NAME: &str = "Game.Tests.Beta(\"x\",<1>)&";
const DELTA_NAME: &str = "Game.Tests.Delta";
const FALLBACK_NAME: &str = "Epsilon";
const NUMERIC_ESCAPED: &str = "a&#65;&#x42;&unknown;&";
const NUMERIC_DECODED: &str = "aAB&unknown;&";

#[test]
fn counts_every_case_and_lists_failed_full_names_unescaped() {
    let report = parse_nunit(SAMPLE);
    assert_eq!(report.total, EXPECTED_TOTAL);
    assert_eq!(report.passed, EXPECTED_PASSED);
    assert_eq!(report.skipped, EXPECTED_SKIPPED);
    assert_eq!(report.failed, vec![ESCAPED_NAME, DELTA_NAME, FALLBACK_NAME]);
}

#[test]
fn empty_document_has_no_case() {
    assert_eq!(parse_nunit(""), NunitReport::default());
}

#[test]
fn unescape_handles_numeric_references_and_leaves_unknown_entities() {
    assert_eq!(unescape_xml(NUMERIC_ESCAPED), NUMERIC_DECODED);
}
