#![forbid(unsafe_code)]
use std::io::{Read,Write};
use std::process::ExitCode;
use tempfile::NamedTempFile;
fn read_bounded(path:&str) -> Result<Vec<u8>,Box<dyn std::error::Error>> {
  if !std::fs::metadata(path)?.is_file() { return Err("input must be a regular file".into()); }
  let file=std::fs::File::open(path)?;
  if !file.metadata()?.is_file() { return Err("input must be a regular file".into()); }
  let mut bytes=Vec::new();
  file.take((atto_dev_core::MAX_BYTES+1) as u64).read_to_end(&mut bytes)?;
  if bytes.len()>atto_dev_core::MAX_BYTES { return Err("input exceeds byte budget".into()); }
  Ok(bytes)
}
fn run() -> Result<(String,ExitCode),Box<dyn std::error::Error>> {
  let mut argv:Vec<String>=std::env::args_os().map(|a|a.into_string().map_err(|_|"arguments must be UTF-8")).collect::<Result<_,_>>()?;
  argv[0]="atto-dev".into();
  if argv.len()==2 && matches!(argv[1].as_str(),"--help"|"-h") { return Ok(("Usage: atto-dev plan --before FILE --after FILE".into(),ExitCode::SUCCESS)); }
  if argv.len()==2 && matches!(argv[1].as_str(),"--version"|"-V") { return Ok((format!("atto-dev {}",env!("CARGO_PKG_VERSION")),ExitCode::SUCCESS)); }
  if ["FLAGS2ENV_ALLOW_UNKNOWN","FLAGS2ENV_ALLOW_HIDDEN"].iter().any(|k|std::env::var_os(k).is_some()) { return Err("permissive options unavailable".into()); }
  let mut seen=std::collections::BTreeSet::new();
  let mut args=argv.iter().skip(1);
  while let Some(arg)=args.next() {
    let (key,inline)=arg.split_once('=').map_or((arg.as_str(),None),|(k,v)|(k,Some(v)));
    match key {
      "--before"|"--after" => {
        if !seen.insert(key) { return Err("option repeated".into()); }
        let value=inline.or_else(||args.next().map(String::as_str));
        if value.map_or(true,|v|v.is_empty() || (inline.is_none() && v.starts_with('-'))) { return Err("option needs value".into()); }
      }
      _ if key.starts_with('-') => return Err("unsupported option".into()),
      _ => {}
    }
  }
  if seen.len()!=2 { return Err("all options must be explicit".into()); }
  let mut config=NamedTempFile::new()?;
  config.write_all(include_bytes!("../cli-flags.toml"))?;
  config.flush()?;
  let path=config.path().to_str().ok_or("invalid schema path")?;
  let parser=flags2env::BundledFlags2Env::new();
  parser.audit_config(Some(path)).map_err(|_|"invalid flag schema")?;
  let parsed=parser.parse_structured(&argv,Some(path)).map_err(|_|"could not parse arguments")?;
  if !parsed.errors.is_empty() || !parsed.unknown_options.is_empty() { return Err(parsed.redacted_diagnostic_summary().into()); }
  let required=|key:&str| parsed.provided_flags.get(key).filter(|s|!s.is_empty()).map(String::as_str).ok_or_else(||format!("missing explicit {key}"));
  if parsed.extras.len() != 1 || parsed.extras[0] != "plan" { return Err("expected plan".into()); }
  let before = atto_dev_core::Manifest::parse(&read_bounded(required("ATTO_DEV_BEFORE")?)?)?;
  let after = atto_dev_core::Manifest::parse(&read_bounded(required("ATTO_DEV_AFTER")?)?)?;
  let plan = atto_dev_core::plan(&before,&after)?;
  let status = if plan.decision == atto_dev_core::Decision::Blocked { ExitCode::from(3) } else { ExitCode::SUCCESS };
  Ok((serde_json::to_string(&plan)?,status))
}
fn main()->ExitCode {
  match run() {
    Ok((output,status)) => { if writeln!(std::io::stdout().lock(),"{output}").is_err() { return ExitCode::from(2); } status }
    Err(e) => { eprintln!("atto-dev: {e}"); ExitCode::from(2) }
  }
}
