use alloc::string::String;
use core::fmt;

use bon::Builder;
use compact_str::CompactString;

#[cfg(feature = "std")]
use crate::utils::name_normalization::{normalize_name, normalize_publisher};
use crate::{Manifest, Version, installer::InstallerType, locale::DefaultLocaleManifest};

#[derive(Builder, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "PascalCase"))]
pub struct AppsAndFeaturesEntry {
    /// The package name as it appears in Apps and Features.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[builder(into)]
    pub display_name: Option<CompactString>,

    /// The publisher as it appears in Apps and Features.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[builder(into)]
    pub publisher: Option<CompactString>,

    /// The version as it appears in Apps and Features.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[builder(into)]
    pub display_version: Option<Version>,

    /// The product code of the installed package.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[builder(into)]
    pub product_code: Option<String>,

    /// The upgrade code of the installed package, shared by its versions.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[builder(into)]
    pub upgrade_code: Option<String>,

    /// The type of installer the entry was installed with.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[builder(into)]
    pub installer_type: Option<InstallerType>,
}

impl AppsAndFeaturesEntry {
    /// Returns `true` if all the `AppsAndFeatureEntry` fields are `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use winget_types::installer::{AppsAndFeaturesEntry, InstallerType};
    /// assert!(AppsAndFeaturesEntry::default().is_empty());
    ///
    /// let arp_entry = AppsAndFeaturesEntry::builder().installer_type(InstallerType::Burn).build();
    /// assert!(!arp_entry.is_empty());
    /// ```
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.display_name.is_none()
            && self.publisher.is_none()
            && self.display_version.is_none()
            && self.product_code.is_none()
            && self.upgrade_code.is_none()
            && self.installer_type.is_none()
    }

    /// Removes values that are equivalent to their respective value in the default locale manifest.
    ///
    /// With the `std` feature enabled, display names and publishers are compared using
    /// winget-cli's respective normalization algorithms. Without `std`, they are compared exactly.
    ///
    /// `AppsAndFeaturesEntry` field -> default locale field:
    /// - Display name -> Package name
    /// - Publisher -> Publisher
    /// - Display version -> Package version
    pub fn deduplicate(&mut self, default_locale_manifest: &DefaultLocaleManifest) {
        if self.display_name.as_deref().is_some_and(|display_name| {
            #[cfg(feature = "std")]
            {
                display_name == default_locale_manifest.package_name.as_str()
                    || normalize_name(display_name)
                        == normalize_name(default_locale_manifest.package_name.as_str())
            }
            #[cfg(not(feature = "std"))]
            {
                display_name == default_locale_manifest.package_name.as_str()
            }
        }) {
            self.display_name = None;
        }

        if self.publisher.as_deref().is_some_and(|publisher| {
            #[cfg(feature = "std")]
            {
                publisher == default_locale_manifest.publisher.as_str()
                    || normalize_publisher(publisher)
                        == normalize_publisher(default_locale_manifest.publisher.as_str())
            }
            #[cfg(not(feature = "std"))]
            {
                publisher == default_locale_manifest.publisher.as_str()
            }
        }) {
            self.publisher = None;
        }

        if self
            .display_version
            .as_ref()
            .is_some_and(|display_version| {
                display_version == default_locale_manifest.package_version()
            })
        {
            self.display_version = None;
        }
    }
}

impl fmt::Debug for AppsAndFeaturesEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppsAndFeaturesEntry")
            .field("DisplayName", &self.display_name)
            .field("Publisher", &self.publisher)
            .field("DisplayVersion", &self.display_version)
            .field("ProductCode", &self.product_code)
            .field("UpgradeCode", &self.upgrade_code)
            .field("InstallerType", &self.installer_type)
            .finish()
    }
}

impl Default for AppsAndFeaturesEntry {
    fn default() -> Self {
        Self::builder().build()
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use crate::locale::{PackageName, Publisher};

    #[rstest::rstest]
    #[case("dataflare", "Dataflare", true)]
    #[case("Example LLC Tools", "Example", true)]
    #[case("Other Publisher", "Example", false)]
    #[case("Example Tools", "Example", false)]
    fn deduplicate_compares_normalized_publishers(
        #[case] arp_publisher: &str,
        #[case] locale_publisher: &str,
        #[case] equivalent: bool,
    ) {
        let default_locale_manifest = DefaultLocaleManifest {
            publisher: Publisher::new(locale_publisher).unwrap(),
            ..Default::default()
        };
        let mut entry = AppsAndFeaturesEntry::builder()
            .publisher(arp_publisher)
            .product_code("{PRODUCT-CODE}")
            .build();
        entry.deduplicate(&default_locale_manifest);
        assert_eq!(
            entry.publisher.as_deref(),
            if equivalent {
                None
            } else {
                Some(arp_publisher)
            }
        );
        assert_eq!(entry.product_code.as_deref(), Some("{PRODUCT-CODE}"));
    }

    #[rstest::rstest]
    #[case("Example Product version 2.1.7")]
    #[case("Example Product (Preview) arm64")]
    fn deduplicate_removes_normalized_display_name_match(#[case] display_name: &str) {
        let default_locale_manifest = DefaultLocaleManifest {
            package_name: PackageName::new("Example Product").unwrap(),
            ..Default::default()
        };
        let mut entry = AppsAndFeaturesEntry::builder()
            .display_name(display_name)
            .product_code("{PRODUCT-CODE}")
            .build();

        entry.deduplicate(&default_locale_manifest);

        assert_eq!(entry.display_name.as_deref(), None);
        assert_eq!(entry.product_code.as_deref(), Some("{PRODUCT-CODE}"));
    }

    #[test]
    fn deduplicate_preserves_distinct_display_name() {
        let default_locale_manifest = DefaultLocaleManifest {
            package_name: PackageName::new("Example Product").unwrap(),
            ..Default::default()
        };
        let mut entry = AppsAndFeaturesEntry::builder()
            .display_name("Different Product")
            .build();

        entry.deduplicate(&default_locale_manifest);

        assert_eq!(entry.display_name.as_deref(), Some("Different Product"));
    }
}
