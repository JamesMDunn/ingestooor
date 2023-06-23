export abstract class Utility {
  abstract getMintDecimals(mint: string): Promise<number>;
  abstract resolveProgramId(programPubkey: string, programName: string): Promise<number>;
}
