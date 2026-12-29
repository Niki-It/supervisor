import type { RpcClient } from "./rpc/client.ts";

export interface WorkflowContext
{
    readonly rpc: RpcClient;
    readonly args: readonly string[];
    readonly signal: AbortSignal;
}

export interface Workflow
{
    run(ctx: WorkflowContext): Promise<unknown>;
}
