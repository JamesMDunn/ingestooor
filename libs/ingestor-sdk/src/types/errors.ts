export class RequeueException extends Error {
  constructor(message?: string) {
    super(message);
  }
}

export class DLQException extends Error {
  constructor(message?: string) {
    super(message);
  }
}
