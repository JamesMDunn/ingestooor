import type { IParser } from "@lib/ingestor-sdk";

import { PhoenixFillParser } from "./clob/phoenix";

//adding a parser? add it here!
//all parsers must have an empty constructor!!
export const ALL_PARSERS: [{ new (): IParser }] = [PhoenixFillParser];
