import type { GraphContext } from "./primitives/index.ts";

export interface WorkflowContext extends GraphContext<WorkflowContext>
{
    readonly args: readonly string[];
    readonly signal: AbortSignal;
}

export interface Workflow
{
    run(ctx: WorkflowContext): Promise<unknown>;
}
