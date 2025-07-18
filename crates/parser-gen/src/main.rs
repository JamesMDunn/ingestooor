use std::{
    env,
    fs::File,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::Result;
use clap::{Args, Parser};

use serde_json::Value;

#[derive(Parser, PartialEq, Eq, Debug)]
pub struct ParserGen {
    #[clap(short)]
    pub idl: String,
}

fn main() -> Result<()> {
    let args = ParserGen::parse();
    println!("{:#?}", args);
    let mut file_path = env::current_dir()?;
    file_path.push(args.idl);
    read_idl(file_path)?;

    Ok(())
}

fn read_idl(path: PathBuf) -> Result<()> {
    // read file, see if it has anchor spec, else we need to convert it.
    // get new idl
    let file = File::open(path.clone()).expect("to open idl");
    let idl: Value = serde_json::from_reader(file).expect("idl to be json");

    match idl.get("metadata") {
        Some(metadata) => match metadata.get("spec") {
            Some(_) => {
                println!("idl already converted");
            }
            None => {
                // run commnad to anchor convert
                let mut anchor_convert = Command::new("anchor")
                    .args(["idl", "convert", path.to_str().unwrap()])
                    .spawn()?;
                let convert_data = anchor_convert
                    .stdout
                    .take()
                    .expect("anchor convert to have stdout");

                println!("{:#?}", convert_data);
            }
        },
        None => panic!("Add metadata.address to the idl"),
    }

    Ok(())
}
