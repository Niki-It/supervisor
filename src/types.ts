export interface WorkflowContext
{
    readonly args: readonly string[];
    readonly signal: AbortSignal;
}

export interface Workflow
{
    run(ctx: WorkflowContext): Promise<unknown>;
}
