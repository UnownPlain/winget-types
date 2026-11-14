use super::portable_command_alias::PortableCommandAlias;
use crate::BoundedPath;

/// A file inside an archive that WinGet runs as the installer.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "PascalCase"))]
pub struct NestedInstallerFiles {
    /// The path to the file, relative to the root of the archive.
    pub relative_file_path: BoundedPath<512>,

    /// The command alias used to run the file, if it's a portable package.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            deserialize_with = "crate::utils::deserialize_empty_as_none",
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub portable_command_alias: Option<PortableCommandAlias>,
}

impl NestedInstallerFiles {
    /// Creates a `NestedInstallerFiles` for the file at `relative_file_path`, without a portable
    /// command alias.
    ///
    /// # Examples
    ///
    /// ```
    /// use winget_types::installer::NestedInstallerFiles;
    ///
    /// let files = NestedInstallerFiles {
    ///     portable_command_alias: "app".parse().ok(),
    ///     ..NestedInstallerFiles::new(r"bin\app.exe".parse()?)
    /// };
    ///
    /// assert_eq!(files.relative_file_path.as_str(), r"bin\app.exe");
    /// # Ok::<(), winget_types::LengthError>(())
    /// ```
    #[must_use]
    pub const fn new(relative_file_path: BoundedPath<512>) -> Self {
        Self {
            relative_file_path,
            portable_command_alias: None,
        }
    }
}

#[cfg(feature = "serde")]
pub(crate) fn serialize_nested_files<S: serde::Serializer>(
    files: &crate::BoundedSet<NestedInstallerFiles, 1024>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use alloc::{collections::BTreeMap, vec::Vec};

    use serde::ser::{Error, SerializeSeq};

    // Write the final path verbatim so BoundedPath doesn't normalize away the prefixes.
    #[derive(serde::Serialize)]
    #[serde(rename_all = "PascalCase")]
    struct File<'a> {
        relative_file_path: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        portable_command_alias: Option<&'a PortableCommandAlias>,
    }

    // Keep the unprefixed alias first, then follow the existing prefix order.
    let mut entries = files
        .iter()
        .map(|file| {
            let path = &file.relative_file_path;
            let dots = path
                .as_str()
                .split(['/', '\\'])
                .take_while(|part| *part == ".")
                .count();
            (
                path.normalized(),
                dots,
                file.portable_command_alias.as_ref(),
            )
        })
        .collect::<Vec<_>>();
    entries.sort_unstable();

    let mut seq = serializer.serialize_seq(Some(entries.len()))?;
    for group in entries.chunk_by(|a, b| a.0 == b.0) {
        // Only an existing leading dot opts an executable into the winget-pkgs workaround.
        let use_prefixes = group.iter().any(|(_, dots, _)| *dots > 0);
        let mut aliases = BTreeMap::new();
        for (path, _, alias) in group {
            let count = match alias {
                Some(alias) if use_prefixes => {
                    let next = aliases.len();
                    *aliases.entry(alias).or_insert(next)
                }
                _ => 0,
            };
            let prefixed;
            let relative_file_path = if count == 0 {
                path.as_str()
            } else {
                prefixed = BoundedPath::<512>::new(alloc::format!("{}{path}", r".\".repeat(count)))
                    .map_err(S::Error::custom)?;
                prefixed.as_str()
            };
            seq.serialize_element(&File {
                relative_file_path,
                portable_command_alias: *alias,
            })?;
        }
    }
    seq.end()
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use alloc::vec::Vec;

    use rstest::rstest;

    use super::NestedInstallerFiles;
    use crate::{
        BoundedSet,
        installer::{Architecture, Installer, InstallerManifest},
    };

    #[rstest]
    #[case("app/bin/app.exe", r"app\bin\app.exe")]
    #[case(r"app\bin/app.exe", r"app\bin\app.exe")]
    #[case(r"app\bin\app.exe", r"app\bin\app.exe")]
    #[case("app/./bin/../app.exe/", r"app\app.exe")]
    #[case("app//bin/app.exe", r"app\bin\app.exe")]
    #[case(".", ".")]
    fn nested_installer_files_serialize_windows_paths(#[case] input: &str, #[case] expected: &str) {
        let file = NestedInstallerFiles::new(input.parse().unwrap());
        let yaml = serde_yaml::to_string(&file).unwrap();
        assert_eq!(
            yaml.trim_end(),
            alloc::format!("RelativeFilePath: {expected}")
        );

        #[cfg(feature = "serde-saphyr")]
        assert_eq!(
            serde_yaml::from_str::<NestedInstallerFiles>(&serde_saphyr::to_string(&file).unwrap())
                .unwrap()
                .relative_file_path
                .as_str(),
            expected
        );

        let decoded: NestedInstallerFiles = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(decoded.relative_file_path.as_str(), expected);
    }

    #[rstest]
    #[case(true)]
    #[case(false)]
    fn nested_aliases_use_minimum_dot_prefixes(#[case] use_prefixes: bool) {
        for count in 1..=4 {
            let files = BoundedSet::try_from_iter(
                (0..count)
                    .map(|index| NestedInstallerFiles {
                        relative_file_path: if use_prefixes {
                            alloc::format!("{}bin/nub.exe", "./".repeat(index + 2))
                                .parse()
                                .unwrap()
                        } else {
                            "bin/./nub.exe".parse().unwrap()
                        },
                        portable_command_alias: Some(alloc::format!("nub{index}").parse().unwrap()),
                    })
                    .chain(core::iter::once(NestedInstallerFiles {
                        relative_file_path: r".\bin\other.exe".parse().unwrap(),
                        portable_command_alias: Some("other".parse().unwrap()),
                    })),
            )
            .unwrap();
            let installer = Installer {
                nested_installer_files: files.clone(),
                ..Installer::new(
                    Architecture::X64,
                    "https://example.com/app.zip".parse().unwrap(),
                    "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
                        .parse()
                        .unwrap(),
                )
            };
            let manifest = InstallerManifest {
                nested_installer_files: files,
                ..InstallerManifest::new("Contoso.App".parse().unwrap(), "1.0".parse().unwrap())
            };
            for yaml in [
                serde_yaml::to_string(&installer).unwrap(),
                serde_yaml::to_string(&manifest).unwrap(),
            ] {
                let value: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
                let files = value["NestedInstallerFiles"].as_sequence().unwrap();
                let paths = files
                    .iter()
                    .filter(|file| {
                        file["PortableCommandAlias"]
                            .as_str()
                            .unwrap()
                            .starts_with("nub")
                    })
                    .map(|file| file["RelativeFilePath"].as_str().unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(paths.len(), count);
                for (index, path) in paths.into_iter().enumerate() {
                    assert_eq!(
                        path,
                        alloc::format!(
                            "{}bin\\nub.exe",
                            r".\".repeat(if use_prefixes { index } else { 0 })
                        )
                    );
                }
                assert!(
                    files
                        .iter()
                        .any(|file| file["RelativeFilePath"].as_str() == Some(r"bin\other.exe"))
                );
            }
        }
    }
}
