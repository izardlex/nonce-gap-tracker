//! Group records by account and work out which nonces never landed.

use std::collections::BTreeMap;

use crate::parse::TxRecord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub from: u64,
    pub to: u64,
}

impl Gap {
    pub fn missing(&self) -> u64 {
        self.to - self.from + 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressReport {
    pub address: String,
    pub tx_count: usize,
    pub first_nonce: u64,
    pub last_nonce: u64,
    pub gaps: Vec<Gap>,
    pub duplicates: Vec<u64>,
}

impl AddressReport {
    pub fn has_gaps(&self) -> bool {
        !self.gaps.is_empty()
    }
}

pub fn build_reports(records: &[TxRecord]) -> Vec<AddressReport> {
    let mut grouped: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for record in records {
        grouped
            .entry(record.address.as_str())
            .or_default()
            .push(record.nonce);
    }

    grouped
        .into_iter()
        .map(|(address, mut nonces)| {
            let tx_count = nonces.len();
            nonces.sort_unstable();

            let mut unique: Vec<u64> = Vec::with_capacity(nonces.len());
            let mut duplicates = Vec::new();
            for nonce in nonces {
                if unique.last() == Some(&nonce) {
                    duplicates.push(nonce);
                } else {
                    unique.push(nonce);
                }
            }

            let first_nonce = unique[0];
            let last_nonce = *unique.last().unwrap();
            let mut gaps = Vec::new();
            let mut expected = first_nonce;
            for nonce in &unique {
                if *nonce > expected {
                    gaps.push(Gap {
                        from: expected,
                        to: nonce - 1,
                    });
                }
                expected = nonce.saturating_add(1);
            }

            AddressReport {
                address: address.to_string(),
                tx_count,
                first_nonce,
                last_nonce,
                gaps,
                duplicates,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(address: &str, nonce: u64) -> TxRecord {
        TxRecord {
            address: address.to_string(),
            nonce,
        }
    }

    #[test]
    fn finds_middle_gap() {
        let records = [record("0xa", 1), record("0xa", 2), record("0xa", 5)];
        let reports = build_reports(&records);
        assert_eq!(reports[0].gaps, vec![Gap { from: 3, to: 4 }]);
        assert_eq!(reports[0].gaps[0].missing(), 2);
    }

    #[test]
    fn keeps_accounts_separate() {
        let records = [record("0xa", 1), record("0xb", 9), record("0xa", 3)];
        let reports = build_reports(&records);
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].address, "0xa");
        assert_eq!(reports[1].first_nonce, 9);
    }

    #[test]
    fn reports_duplicate_nonces() {
        let records = [record("0xa", 4), record("0xa", 4), record("0xa", 5)];
        let reports = build_reports(&records);
        assert_eq!(reports[0].duplicates, vec![4]);
        assert_eq!(reports[0].tx_count, 3);
        assert!(reports[0].gaps.is_empty());
    }

    #[test]
    fn sorts_unordered_input() {
        let records = [record("0xa", 6), record("0xa", 2), record("0xa", 4)];
        let reports = build_reports(&records);
        assert_eq!(reports[0].first_nonce, 2);
        assert_eq!(reports[0].last_nonce, 6);
        assert_eq!(
            reports[0].gaps,
            vec![Gap { from: 3, to: 3 }, Gap { from: 5, to: 5 }]
        );
    }

    #[test]
    fn single_nonce_has_no_gaps() {
        let reports = build_reports(&[record("0xa", 42)]);
        assert_eq!(reports[0].first_nonce, 42);
        assert_eq!(reports[0].last_nonce, 42);
        assert!(!reports[0].has_gaps());
    }
}
