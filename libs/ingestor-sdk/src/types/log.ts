/* eslint-disable */
export interface ILogger {
  error(message: any, ...optionalParams: any[]): any;
  warn(message: any, ...optionalParams: any[]): any;
  log(message: any, ...optionalParams: any[]): any;
  debug(message: any, ...optionalParams: any[]): any;
  verbose(message: any, ...optionalParams: any[]): any;
}

export class ConsoleLogger implements ILogger {
  error(message: any, ...optionalParams: any[]): any {
    console.error(message, ...optionalParams);
  }
  warn(message: any, ...optionalParams: any[]): any {
    console.warn(message, ...optionalParams);
  }
  log(message: any, ...optionalParams: any[]): any {
    console.log(message, ...optionalParams);
  }
  debug(message: any, ...optionalParams: any[]): any {
    console.debug(message, ...optionalParams);
  }
  verbose(message: any, ...optionalParams: any[]): any {
    console.debug(message, ...optionalParams);
  }
}
