use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{
    bigworld_packed::{
        PackedDocument, PackedError, PackedSection, PackedValue, parse_packed_document,
    },
    models::VehicleClass,
};

pub(crate) const NATION_KEYS: [&str; 11] = [
    "china", "czech", "france", "germany", "italy", "japan", "poland", "sweden", "uk", "usa",
    "ussr",
];
const MAX_PACKAGE_ENTRY_SIZE: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VehicleCatalogProbeEntry {
    /// Raw, nation-local `id` from the catalog. This is not a typeCompDescr.
    pub vehicle_id: u32,
    pub vehicle_class: VehicleClass,
    pub nation_key: String,
    pub source_record_id: u32,
    pub vehicle_key: String,
    pub source_tag: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CatalogExtraction {
    pub total_records: usize,
    pub non_section_records: usize,
    pub missing_id: usize,
    pub missing_tags: usize,
    pub unknown_class: usize,
    pub class_conflicts: usize,
    pub duplicate_id_groups: usize,
    pub duplicate_id_class_conflicts: usize,
    pub user_string_records: usize,
    pub short_user_string_records: usize,
    pub non_section_field_names: BTreeSet<String>,
    pub direct_record_field_names: BTreeSet<String>,
    pub entries: Vec<VehicleCatalogProbeEntry>,
}

impl CatalogExtraction {
    #[cfg(test)]
    pub(crate) fn class_counts(&self) -> BTreeMap<VehicleClass, usize> {
        let mut counts = BTreeMap::new();
        for entry in &self.entries {
            *counts.entry(entry.vehicle_class).or_default() += 1;
        }
        counts
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CatalogProbeReport {
    pub source_fingerprint: String,
    pub files_read: usize,
    pub format_versions: BTreeSet<u8>,
    pub total_records: usize,
    pub non_section_records: usize,
    pub missing_id: usize,
    pub missing_tags: usize,
    pub unknown_class: usize,
    pub class_conflicts: usize,
    pub duplicate_id_groups: usize,
    pub duplicate_id_class_conflicts: usize,
    pub user_string_records: usize,
    pub short_user_string_records: usize,
    pub non_section_field_names: BTreeSet<String>,
    pub direct_record_field_names: BTreeSet<String>,
    pub entries: Vec<VehicleCatalogProbeEntry>,
}

impl CatalogProbeReport {
    #[cfg(test)]
    pub(crate) fn class_counts(&self) -> BTreeMap<VehicleClass, usize> {
        let mut counts = BTreeMap::new();
        for entry in &self.entries {
            *counts.entry(entry.vehicle_class).or_default() += 1;
        }
        counts
    }
}

#[derive(Debug, Error)]
pub(crate) enum CatalogProbeError {
    #[error("catalog package could not be opened")]
    PackageOpen,
    #[error("catalog package is not a supported ZIP archive")]
    InvalidPackage,
    #[error("required catalog entry is missing")]
    MissingCatalogEntry,
    #[error("catalog entry compression method is unsupported by this spike")]
    UnsupportedCompression,
    #[error("catalog entry exceeds the configured size limit")]
    CatalogEntryTooLarge,
    #[error("catalog entry could not be read completely")]
    CatalogEntryRead,
    #[error("catalog PackedSection is invalid: {0}")]
    Packed(#[from] PackedError),
}

fn fingerprint_start(metadata: &std::fs::Metadata) -> Sha256 {
    let mut fingerprint = Sha256::new();
    fingerprint.update(b"afterbattle-vehicle-catalog-source-v1\0");
    fingerprint.update(metadata.len().to_le_bytes());
    if let Ok(modified) = metadata.modified()
        && let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH)
    {
        fingerprint.update(duration.as_nanos().to_le_bytes());
    }
    fingerprint
}

fn update_fingerprint(fingerprint: &mut Sha256, entry_name: &str, bytes: &[u8]) {
    fingerprint.update((entry_name.len() as u64).to_le_bytes());
    fingerprint.update(entry_name.as_bytes());
    fingerprint.update((bytes.len() as u64).to_le_bytes());
    fingerprint.update(bytes);
}

pub(crate) fn fingerprint_package(package_path: &Path) -> Result<String, CatalogProbeError> {
    let file = File::open(package_path).map_err(|_| CatalogProbeError::PackageOpen)?;
    let metadata = file
        .metadata()
        .map_err(|_| CatalogProbeError::PackageOpen)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| CatalogProbeError::InvalidPackage)?;
    let mut fingerprint = fingerprint_start(&metadata);
    for nation_key in NATION_KEYS {
        let entry_name = format!("scripts/item_defs/vehicles/{nation_key}/list.xml");
        let bytes = read_catalog_entry(&mut archive, &entry_name)?;
        update_fingerprint(&mut fingerprint, &entry_name, &bytes);
    }
    Ok(format!("{:x}", fingerprint.finalize()))
}

pub(crate) fn probe_package(package_path: &Path) -> Result<CatalogProbeReport, CatalogProbeError> {
    let file = File::open(package_path).map_err(|_| CatalogProbeError::PackageOpen)?;
    let metadata = file
        .metadata()
        .map_err(|_| CatalogProbeError::PackageOpen)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| CatalogProbeError::InvalidPackage)?;
    let mut report = CatalogProbeReport::default();
    let mut fingerprint = fingerprint_start(&metadata);

    for nation_key in NATION_KEYS {
        let entry_name = format!("scripts/item_defs/vehicles/{nation_key}/list.xml");
        let bytes = read_catalog_entry(&mut archive, &entry_name)?;
        update_fingerprint(&mut fingerprint, &entry_name, &bytes);
        let document = parse_packed_document(&bytes)?;
        let extraction = extract_catalog(nation_key, &document);
        report.files_read += 1;
        report.format_versions.insert(document.version);
        report.total_records += extraction.total_records;
        report.non_section_records += extraction.non_section_records;
        report.missing_id += extraction.missing_id;
        report.missing_tags += extraction.missing_tags;
        report.unknown_class += extraction.unknown_class;
        report.class_conflicts += extraction.class_conflicts;
        report.duplicate_id_groups += extraction.duplicate_id_groups;
        report.duplicate_id_class_conflicts += extraction.duplicate_id_class_conflicts;
        report.user_string_records += extraction.user_string_records;
        report.short_user_string_records += extraction.short_user_string_records;
        report
            .non_section_field_names
            .extend(extraction.non_section_field_names);
        report
            .direct_record_field_names
            .extend(extraction.direct_record_field_names);
        report.entries.extend(extraction.entries);
    }
    report.entries.sort_by(|left, right| {
        (&left.nation_key, left.source_record_id, left.vehicle_class).cmp(&(
            &right.nation_key,
            right.source_record_id,
            right.vehicle_class,
        ))
    });
    report.source_fingerprint = format!("{:x}", fingerprint.finalize());
    Ok(report)
}

fn read_catalog_entry<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    entry_name: &str,
) -> Result<Vec<u8>, CatalogProbeError> {
    let mut entry = archive
        .by_name(entry_name)
        .map_err(|_| CatalogProbeError::MissingCatalogEntry)?;
    if entry.compression() != zip::CompressionMethod::Stored {
        return Err(CatalogProbeError::UnsupportedCompression);
    }
    let declared_size = entry.size();
    if declared_size > MAX_PACKAGE_ENTRY_SIZE {
        return Err(CatalogProbeError::CatalogEntryTooLarge);
    }
    let capacity =
        usize::try_from(declared_size).map_err(|_| CatalogProbeError::CatalogEntryTooLarge)?;
    let mut bytes = Vec::with_capacity(capacity);
    entry
        .by_ref()
        .take(MAX_PACKAGE_ENTRY_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| CatalogProbeError::CatalogEntryRead)?;
    let actual_size =
        u64::try_from(bytes.len()).map_err(|_| CatalogProbeError::CatalogEntryTooLarge)?;
    if actual_size > MAX_PACKAGE_ENTRY_SIZE {
        return Err(CatalogProbeError::CatalogEntryTooLarge);
    }
    if actual_size != declared_size {
        return Err(CatalogProbeError::CatalogEntryRead);
    }
    Ok(bytes)
}

pub(crate) fn extract_catalog(nation_key: &str, document: &PackedDocument) -> CatalogExtraction {
    #[derive(Debug)]
    struct Candidate {
        id: u32,
        class: VehicleClass,
        vehicle_key: String,
    }

    let mut result = CatalogExtraction::default();
    let mut candidates: BTreeMap<u32, Vec<Candidate>> = BTreeMap::new();
    result.total_records = document.root.children.len();

    for record in &document.root.children {
        let Some(section) = record.value.as_section() else {
            result.non_section_records += 1;
            result.non_section_field_names.insert(record.name.clone());
            continue;
        };
        result
            .direct_record_field_names
            .extend(section.children.iter().map(|child| child.name.clone()));
        if unique_direct_value(section, "userString").is_some() {
            result.user_string_records += 1;
        }
        if unique_direct_value(section, "shortUserString").is_some() {
            result.short_user_string_records += 1;
        }

        let id = unique_direct_value(section, "id")
            .and_then(PackedValue::as_integer)
            .and_then(|value| u32::try_from(value).ok());
        let tags = unique_direct_value(section, "tags").and_then(PackedValue::as_string);
        if id.is_none() {
            result.missing_id += 1;
        }
        if tags.is_none() {
            result.missing_tags += 1;
        }
        let (Some(id), Some(tags)) = (id, tags) else {
            continue;
        };
        let class = match class_from_tags(tags) {
            Ok(class) => class,
            Err(ClassTagError::Missing) => {
                result.unknown_class += 1;
                continue;
            }
            Err(ClassTagError::Conflict) => {
                result.class_conflicts += 1;
                continue;
            }
        };
        candidates.entry(id).or_default().push(Candidate {
            id,
            class,
            vehicle_key: record.name.clone(),
        });
    }

    for group in candidates.into_values() {
        if group.len() > 1 {
            result.duplicate_id_groups += 1;
            let classes: BTreeSet<_> = group.iter().map(|candidate| candidate.class).collect();
            if classes.len() > 1 {
                result.duplicate_id_class_conflicts += 1;
            }
            continue;
        }
        let candidate = &group[0];
        result.entries.push(VehicleCatalogProbeEntry {
            vehicle_id: candidate.id,
            vehicle_class: candidate.class,
            nation_key: nation_key.to_owned(),
            source_record_id: candidate.id,
            vehicle_key: candidate.vehicle_key.clone(),
            source_tag: candidate.class.source_tag().to_owned(),
        });
    }
    result
        .entries
        .sort_by_key(|entry| (entry.source_record_id, entry.vehicle_class));
    result
}

fn unique_direct_value<'a>(section: &'a PackedSection, name: &str) -> Option<&'a PackedValue> {
    let mut matches = section
        .children
        .iter()
        .filter(|child| child.name == name)
        .map(|child| &child.value);
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClassTagError {
    Missing,
    Conflict,
}

fn class_from_tags(tags: &str) -> Result<VehicleClass, ClassTagError> {
    let mut found = None;
    for tag in tags.split_whitespace() {
        let class = match tag {
            "lightTank" => Some(VehicleClass::LightTank),
            "mediumTank" => Some(VehicleClass::MediumTank),
            "heavyTank" => Some(VehicleClass::HeavyTank),
            "AT-SPG" => Some(VehicleClass::TankDestroyer),
            "SPG" => Some(VehicleClass::Spg),
            _ => None,
        };
        if let Some(class) = class
            && found.replace(class).is_some()
        {
            return Err(ClassTagError::Conflict);
        }
    }
    found.ok_or(ClassTagError::Missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bigworld_packed::{PackedNode, PackedSection, PackedValue};
    use std::io::{Cursor, Write};

    fn record(key: &str, id: Option<i64>, tags: Option<&str>) -> PackedNode {
        let mut children = Vec::new();
        if let Some(id) = id {
            children.push(PackedNode {
                name: "id".into(),
                value: PackedValue::Integer(id),
            });
        }
        if let Some(tags) = tags {
            children.push(PackedNode {
                name: "tags".into(),
                value: PackedValue::String(tags.into()),
            });
        }
        children.push(PackedNode {
            name: "userString".into(),
            value: PackedValue::String("display-only".into()),
        });
        children.push(PackedNode {
            name: "shortUserString".into(),
            value: PackedValue::String("short-display-only".into()),
        });
        PackedNode {
            name: key.into(),
            value: PackedValue::Section(Box::new(PackedSection {
                value: PackedValue::String(String::new()),
                children,
            })),
        }
    }

    fn document(records: Vec<PackedNode>) -> PackedDocument {
        PackedDocument {
            version: 0,
            string_count: 4,
            root: PackedSection {
                value: PackedValue::String(String::new()),
                children: records,
            },
        }
    }

    fn minimal_packed_catalog() -> Vec<u8> {
        fn descriptor(kind: u8, offset: u32) -> [u8; 4] {
            ((u32::from(kind) << 28) | offset).to_le_bytes()
        }

        let mut nested = Vec::new();
        nested.extend_from_slice(&2_u16.to_le_bytes());
        nested.extend_from_slice(&descriptor(1, 0));
        nested.extend_from_slice(&1_u16.to_le_bytes());
        nested.extend_from_slice(&descriptor(2, 1));
        nested.extend_from_slice(&2_u16.to_le_bytes());
        nested.extend_from_slice(&descriptor(1, 10));
        nested.push(1);
        nested.extend_from_slice(b"heavyTank");

        let mut bytes = crate::bigworld_packed::PACKED_SECTION_MAGIC
            .to_le_bytes()
            .to_vec();
        bytes.push(0);
        for name in [b"vehicle".as_slice(), b"id", b"tags"] {
            bytes.extend_from_slice(name);
            bytes.push(0);
        }
        bytes.push(0);
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&descriptor(1, 0));
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&descriptor(0, nested.len() as u32));
        bytes.extend_from_slice(&nested);
        bytes
    }

    #[test]
    fn maps_all_five_exact_class_tags() {
        let cases = [
            ("lightTank", VehicleClass::LightTank),
            ("mediumTank", VehicleClass::MediumTank),
            ("heavyTank", VehicleClass::HeavyTank),
            ("AT-SPG", VehicleClass::TankDestroyer),
            ("SPG", VehicleClass::Spg),
        ];
        for (tag, expected) in cases {
            assert_eq!(class_from_tags(tag), Ok(expected));
        }
    }

    #[test]
    fn class_tag_need_not_be_first_and_unknown_tags_are_ignored() {
        assert_eq!(
            class_from_tags("premium event mediumTank secret"),
            Ok(VehicleClass::MediumTank)
        );
    }

    #[test]
    fn missing_or_multiple_class_tags_are_rejected() {
        assert_eq!(
            class_from_tags("premium event"),
            Err(ClassTagError::Missing)
        );
        assert_eq!(
            class_from_tags("lightTank premium heavyTank"),
            Err(ClassTagError::Conflict)
        );
    }

    #[test]
    fn missing_id_and_tags_are_reported_without_guessing() {
        let extracted = extract_catalog(
            "test",
            &document(vec![
                record("name-suggests-heavyTank", None, Some("heavyTank")),
                record("medium-looking-key", Some(2), None),
                record("missing-both", None, None),
            ]),
        );
        assert_eq!(extracted.missing_id, 2);
        assert_eq!(extracted.missing_tags, 2);
        assert!(extracted.entries.is_empty());
    }

    #[test]
    fn duplicate_id_is_rejected_even_when_class_matches() {
        let extracted = extract_catalog(
            "test",
            &document(vec![
                record("first", Some(7), Some("lightTank")),
                record("second", Some(7), Some("lightTank")),
            ]),
        );
        assert_eq!(extracted.duplicate_id_groups, 1);
        assert_eq!(extracted.duplicate_id_class_conflicts, 0);
        assert!(extracted.entries.is_empty());
    }

    #[test]
    fn duplicate_id_with_two_classes_is_an_explicit_conflict() {
        let extracted = extract_catalog(
            "test",
            &document(vec![
                record("first", Some(7), Some("lightTank")),
                record("second", Some(7), Some("SPG")),
            ]),
        );
        assert_eq!(extracted.duplicate_id_groups, 1);
        assert_eq!(extracted.duplicate_id_class_conflicts, 1);
        assert!(extracted.entries.is_empty());
    }

    #[test]
    fn name_and_vehicle_key_do_not_influence_class() {
        let extracted = extract_catalog(
            "test",
            &document(vec![record(
                "SPG_heavyTank_misleading",
                Some(42),
                Some("premium lightTank"),
            )]),
        );
        assert_eq!(extracted.entries[0].vehicle_class, VehicleClass::LightTank);
        assert_eq!(extracted.entries[0].vehicle_id, 42);
    }

    #[test]
    fn extraction_is_independent_of_record_order() {
        let first = record("one", Some(1), Some("lightTank"));
        let second = record("two", Some(2), Some("AT-SPG"));
        let forward = extract_catalog("test", &document(vec![first.clone(), second.clone()]));
        let reverse = extract_catalog("test", &document(vec![second, first]));
        assert_eq!(forward, reverse);
        assert_eq!(
            forward.class_counts(),
            BTreeMap::from([
                (VehicleClass::LightTank, 1),
                (VehicleClass::TankDestroyer, 1),
            ])
        );
    }

    #[test]
    fn unknown_and_conflicting_class_records_are_counted() {
        let extracted = extract_catalog(
            "test",
            &document(vec![
                record("unknown", Some(1), Some("premium")),
                record("conflict", Some(2), Some("SPG lightTank")),
            ]),
        );
        assert_eq!(extracted.unknown_class, 1);
        assert_eq!(extracted.class_conflicts, 1);
        assert!(extracted.entries.is_empty());
    }

    #[test]
    fn optional_display_fields_are_only_presence_counters() {
        let extracted = extract_catalog(
            "test",
            &document(vec![record("technical-key", Some(1), Some("heavyTank"))]),
        );
        assert_eq!(extracted.user_string_records, 1);
        assert_eq!(extracted.short_user_string_records, 1);
        let entry = &extracted.entries[0];
        assert_eq!(entry.source_record_id, 1);
        assert_eq!(entry.vehicle_key, "technical-key");
        assert_eq!(entry.source_tag, "heavyTank");
        assert_eq!(entry.nation_key, "test");
    }

    #[test]
    fn package_probe_reads_only_the_eleven_named_catalogs() {
        let fixture = minimal_packed_catalog();
        let output = Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(output);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for nation in NATION_KEYS {
            writer
                .start_file(
                    format!("scripts/item_defs/vehicles/{nation}/list.xml"),
                    options,
                )
                .unwrap();
            writer.write_all(&fixture).unwrap();
        }
        writer.start_file("unrelated/private.bin", options).unwrap();
        writer.write_all(b"must not be parsed").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let temp = tempfile::tempdir().unwrap();
        let package = temp.path().join("synthetic.pkg");
        std::fs::write(&package, bytes).unwrap();

        let report = probe_package(&package).unwrap();
        assert_eq!(report.files_read, 11);
        assert_eq!(report.format_versions, BTreeSet::from([0]));
        assert_eq!(report.total_records, 11);
        assert_eq!(report.entries.len(), 11);
        assert_eq!(
            report.class_counts(),
            BTreeMap::from([(VehicleClass::HeavyTank, 11)])
        );
    }
}
