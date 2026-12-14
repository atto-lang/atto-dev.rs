use atto_dev_core::{plan, Decision, Manifest};
fn before() -> Manifest { Manifest::parse(include_bytes!("../examples/before.json")).unwrap() }
fn after() -> Manifest { Manifest::parse(include_bytes!("../examples/after.json")).unwrap() }
#[test]
fn closure_and_no_change() {
  let p = plan(&before(),&after()).unwrap();
  assert_eq!(p.decision,Decision::Candidate);
  assert_eq!(p.changed,["core"]); assert_eq!(p.affected,["app","core"]);
  assert_eq!(plan(&before(),&before()).unwrap().decision,Decision::NoChange);
}
#[test]
fn changes_block() {
  let mut a=after(); a.runtime_abi="d".repeat(64);
  a.modules.get_mut("core").unwrap().state_sha256="e".repeat(64);
  a.modules.get_mut("app").unwrap().abi_sha256="f".repeat(64);
  let p=plan(&before(),&a).unwrap(); assert_eq!(p.decision,Decision::Blocked); assert_eq!(p.blockers.len(),3);
}
#[test]
fn cycle_and_removed_dependency() {
  let mut b=before(); let mut a=after();
  for m in [&mut b,&mut a] { m.modules.get_mut("core").unwrap().dependencies.push("app".into()); }
  assert_eq!(plan(&b,&a).unwrap().affected,["app","core"]);
  a.modules.remove("app"); assert!(plan(&b,&a).is_err());
}
#[test]
fn removal_and_duplicate_key() {
  let mut a=after(); a.modules.remove("core"); a.modules.get_mut("app").unwrap().dependencies.clear();
  let p=plan(&before(),&a).unwrap(); assert_eq!(p.decision,Decision::Blocked); assert_eq!(p.affected,["app","core"]);
  let json=include_str!("../examples/before.json").replace("\"app\":","\"core\":");
  assert!(Manifest::parse(json.as_bytes()).is_err());
}
