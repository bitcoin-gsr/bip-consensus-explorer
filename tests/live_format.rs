use bip_consensus::parser::parse_bip_table;

#[test]
fn parses_current_multiline_mediawiki_rows() {
    let fixture = r#"
{| class="wikitable sortable"
!Number
!Layer
!Title
!Owner
!Type
!Status
|- style="background-color: #ffffcf"
| [[bip-0347.mediawiki|347]]
| Consensus (soft fork)
| OP_CAT in Tapscript
| Ethan Heilman, Armin Sabouri
| Specification
| Complete
|}
"#;

    let bips = parse_bip_table(fixture).unwrap();
    assert_eq!(bips.len(), 1);
    assert_eq!(bips[0].number, 347);
    assert_eq!(bips[0].title, "OP_CAT in Tapscript");
}
