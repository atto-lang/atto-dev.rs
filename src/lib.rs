#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Module {
  pub code_sha256: String,
  pub abi_sha256: String,
  pub state_sha256: String,
  pub dependencies: Vec<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
  pub schema: String,
  pub project: String,
  pub runtime_abi: String,
  #[serde(deserialize_with = "unique_modules")]
  pub modules: BTreeMap<String, Module>,
}
fn unique_modules<'de,D: serde::Deserializer<'de>>(d:D) -> Result<BTreeMap<String,Module>, D::Error> {
  struct Visitor;
  impl<'de> serde::de::Visitor<'de> for Visitor {
    type Value = BTreeMap<String,Module>;
    fn expecting(&self,f:&mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("unique module names") }
    fn visit_map<A:serde::de::MapAccess<'de>>(self,mut map:A) -> Result<Self::Value,A::Error> {
      let mut result = BTreeMap::new();
      while let Some((k,v)) = map.next_entry::<String,Module>()? {
        if result.len() >= 10_000 || result.insert(k,v).is_some() {
          return Err(serde::de::Error::custom("duplicate module or module budget exceeded"));
        }
      }
      Ok(result)
    }
  }
  d.deserialize_map(Visitor)
}
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Decision { NoChange, Candidate, Blocked }
#[derive(Debug, Serialize)]
pub struct Plan {
  pub schema: &'static str,
  pub evidence: &'static str,
  pub decision: Decision,
  pub changed: Vec<String>,
  pub affected: Vec<String>,
  pub blockers: Vec<String>,
}
fn name(s:&str) -> bool {
  !s.is_empty() && s.len() <= 128 && s.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)))
}
fn digest(s:&str) -> bool { s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }
impl Manifest {
  pub fn parse(bytes:&[u8]) -> Result<Self,String> {
    if bytes.len() > MAX_BYTES { return Err("manifest exceeds byte budget".into()); }
    let m: Self = serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    m.validate()?;
    Ok(m)
  }
  pub fn validate(&self) -> Result<(),String> {
    if self.schema != "atto.dev.manifest.v1" || !name(&self.project) || !digest(&self.runtime_abi) || self.modules.len() > 10_000 {
      return Err("invalid header or module budget".into());
    }
    let mut edges = 0usize;
    for (n,m) in &self.modules {
      if !name(n) || !digest(&m.code_sha256) || !digest(&m.abi_sha256) || !digest(&m.state_sha256) { return Err("invalid module metadata".into()); }
      edges = edges.checked_add(m.dependencies.len()).ok_or("edge overflow")?;
      if edges > 100_000 { return Err("edge budget exceeded".into()); }
      let mut seen = BTreeSet::new();
      for dep in &m.dependencies {
        if !self.modules.contains_key(dep) || !seen.insert(dep) { return Err("missing or duplicate dependency".into()); }
      }
    }
    Ok(())
  }
}
pub fn plan(before:&Manifest,after:&Manifest) -> Result<Plan,String> {
  before.validate()?; after.validate()?;
  if before.project != after.project { return Err("project identity mismatch".into()); }
  let mut blockers = BTreeSet::new();
  if before.runtime_abi != after.runtime_abi { blockers.insert("runtime ABI changed".to_owned()); }
  let names: BTreeSet<_> = before.modules.keys().chain(after.modules.keys()).cloned().collect();
  let mut changed = BTreeSet::new();
  for n in names {
    match (before.modules.get(&n),after.modules.get(&n)) {
      (Some(a),Some(b)) => {
        let ad:BTreeSet<_> = a.dependencies.iter().collect();
        let bd:BTreeSet<_> = b.dependencies.iter().collect();
        if a.code_sha256 != b.code_sha256 || a.abi_sha256 != b.abi_sha256 || a.state_sha256 != b.state_sha256 || ad != bd { changed.insert(n.clone()); }
        if a.abi_sha256 != b.abi_sha256 { blockers.insert(format!("{n}: ABI compatibility unverified")); }
        if a.state_sha256 != b.state_sha256 { blockers.insert(format!("{n}: state migration required")); }
        if ad != bd { blockers.insert(format!("{n}: dependency topology changed")); }
      }
      (None,Some(_)) => { blockers.insert(format!("{n}: new module needs admission")); changed.insert(n); }
      (Some(_),None) => { blockers.insert(format!("{n}: removed module needs retirement")); changed.insert(n); }
      (None,None) => unreachable!(),
    }
  }
  let mut reverse:BTreeMap<&str,BTreeSet<&str>> = BTreeMap::new();
  for graph in [before,after] {
    for (n,m) in &graph.modules {
      for d in &m.dependencies { reverse.entry(d.as_str()).or_default().insert(n.as_str()); }
    }
  }
  let mut affected = changed.clone();
  let mut queue:VecDeque<_> = changed.iter().cloned().collect();
  while let Some(n) = queue.pop_front() {
    if let Some(ds) = reverse.get(n.as_str()) {
      for &d in ds { if affected.insert(d.to_owned()) { queue.push_back(d.to_owned()); } }
    }
  }
  let decision = if !blockers.is_empty() { Decision::Blocked } else if changed.is_empty() { Decision::NoChange } else { Decision::Candidate };
  Ok(Plan { schema:"atto.dev.plan.v1", evidence:"offline_manifest_comparison_not_upgrade_authorization", decision, changed:changed.into_iter().collect(), affected:affected.into_iter().collect(), blockers:blockers.into_iter().collect() })
}
