//! poet-filter's strategy passes the contract of the condensing port (ADR condensing-port).

use poet_filter::Rules;
use poet_filter_testkit::condense_contract;

#[test]
fn the_rules_pass_the_contract() {
    condense_contract(&Rules);
}
