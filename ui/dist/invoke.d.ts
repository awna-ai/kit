import type { InvokeArgs, InvokeOptions } from '@tauri-apps/api/core';
export type Invoke = <T>(command: string, args?: InvokeArgs, options?: InvokeOptions) => Promise<T>;
/** The error payload a command rejects with: a numeric status and a message or null. */
export interface ApiErrorPayload {
    status: number;
    message: string | null;
}
export declare function isApiErrorPayload(value: unknown): value is ApiErrorPayload;
export declare class ApiError extends Error {
    readonly name = "ApiError";
    readonly status: number;
    readonly command: string;
    readonly serverMessage: string | undefined;
    constructor(status: number, command: string, serverMessage?: string);
}
export interface CallEvents {
    call: string;
    settled: string;
}
export interface CreateCallOptions {
    invoke?: Invoke;
    events?: CallEvents;
}
export type Call = <T>(command: string, args?: InvokeArgs, options?: InvokeOptions) => Promise<T>;
export declare function createCall(options?: CreateCallOptions): Call;
