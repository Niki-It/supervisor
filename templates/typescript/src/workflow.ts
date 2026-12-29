import { link, Runtime, SinkBlock, Trigger } from "./primitives.ts";
import type { WorkflowContext } from "./primitives.ts";
import { AgentBlock } from "./agent-block.ts";
import type { AgentCompletion } from "./agent-block.ts";

interface Context extends WorkflowContext<Context>
{
    answer?: string;
}

export async function run(args: string[]): Promise<void>
{
    const runtime = new Runtime<Context>();
    const ctx: Context = { runtime };
    const start = new Trigger<Context, string>();

    // Local behavior. No connection to Core is required.
    const worker = new AgentBlock<Context, string, string>("normalize", async (_, input) =>
    {
        const text = input.trim().replace(/\s+/gu, " ");
        if (!text) throw new Error("Empty input");

        return text;
    });

    const finish = new SinkBlock<Context, AgentCompletion<string, string>>((ctx, done) =>
    {
        if (!done.ok) throw new Error(done.error);
        ctx.answer = done.value;
    });

    link(start.outputs.output, worker.input);
    link(worker.outputs.completed, finish.input);

    runtime.dispatch(start.input, ctx, args[0] ?? "Hello,   workflow!");
    await runtime.whenIdle();

    if (ctx.answer === undefined) throw new Error("No completion received");
    console.log(ctx.answer);
}
