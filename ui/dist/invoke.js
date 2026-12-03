import { invoke as tauriInvoke } from '@tauri-apps/api/core';
export function isApiErrorPayload(value) {
    if (value === null || typeof value !== 'object' || Array.isArray(value))
        return false;
    if (!Object.hasOwn(value, 'status') || !Object.hasOwn(value, 'message'))
        return false;
    const { status, message } = value;
    return typeof status === 'number' && Number.isInteger(status) && status >= 100 && status <= 599
        && (typeof message === 'string' || message === null);
}
export class ApiError extends Error {
    name = 'ApiError';
    status;
    command;
    serverMessage;
    constructor(status, command, serverMessage) {
        super(`${command} failed (${status})` + (serverMessage ? `: ${serverMessage}` : ''));
        this.status = status;
        this.command = command;
        this.serverMessage = serverMessage;
    }
}
export function createCall(options = {}) {
    const { invoke = tauriInvoke, events } = options;
    if (events && (!events.call || !events.settled || events.call === events.settled)) {
        throw new TypeError('Call event names must be non-empty and differ');
    }
    let counter = 0;
    return async (command, args, options) => {
        const id = ++counter;
        const dispatch = (name) => {
            if (typeof globalThis.dispatchEvent === 'function') {
                globalThis.dispatchEvent(new CustomEvent(name, { detail: { id } }));
            }
        };
        if (events)
            dispatch(events.call);
        try {
            return await invoke(command, args, options);
        }
        catch (reason) {
            if (isApiErrorPayload(reason))
                throw new ApiError(reason.status, command, reason.message ?? undefined);
            throw reason;
        }
        finally {
            if (events)
                dispatch(events.settled);
        }
    };
}
