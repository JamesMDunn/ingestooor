import type { IParser } from "@lib/ingestor-sdk";

import { OpenbookParser } from "./clob/openbook";
import { PhoenixParser } from "./clob/phoenix";
import { SystemProgramParser } from "./solana/system-program";

//adding a parser? add it here!
//all parsers must have an empty constructor!!
export const ALL_PARSERS: { new (): IParser }[] = [PhoenixParser, OpenbookParser, SystemProgramParser];
