//! condenser's strategy passes the contract of the condensing port (ADR xwv3).

use condenser::Rules;
use condenser_testkit::condense_contract;

#[test]
fn the_rules_pass_the_contract() {
    condense_contract(&Rules);
}
