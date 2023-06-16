import type { IParser } from "@lib/ingestor-sdk";

import { SerumParser } from "./clob/openbook";
import { PhoenixParser } from "./clob/phoenix";

//adding a parser? add it here!
//all parsers must have an empty constructor!!
export const ALL_PARSERS: { new (): IParser }[] = [PhoenixParser, SerumParser];
