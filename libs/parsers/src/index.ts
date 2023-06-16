import type { IParser } from "@lib/ingestor-sdk";

import { PhoenixParser } from "./clob/phoenix";
import { SerumParser } from "./clob/openbook";

//adding a parser? add it here!
//all parsers must have an empty constructor!!
export const ALL_PARSERS: { new (): IParser }[] = 
    [
        PhoenixParser,
        SerumParser,
    ];
