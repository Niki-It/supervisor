import type { InputPort } from "./block.ts";

export interface WorkflowContext<C extends WorkflowContext<C>>
{
    readonly runtime: Runtime<C>;
}

export class Runtime<TContext extends WorkflowContext<TContext>>
{
    private pending = 0;
    private idle?: PromiseWithResolvers<void>;
    private errors: unknown[] = [];

    public async whenIdle(): Promise<void>
    {
        const errors = this.errors;
        await this.idle?.promise;

        if (errors.length === 1) throw errors[0];
        if (errors.length > 1)
            throw new AggregateError(errors, "Multiple workflow blocks failed");
    }

    public dispatch<TInput>(
        port: InputPort<TContext, TInput>,
        ctx: TContext,
        input: NoInfer<TInput>
    ): void
    {
        if (this.pending === 0)
        {
            this.idle = Promise.withResolvers<void>();
            this.errors = [];
        }
        this.pending++;

        // Yield to the event loop between graph activations, even in a cycle.
        setImmediate(() =>
        {
            void this.execute(port, ctx, input);
        });
    }

    private async execute<TInput>(
        port: InputPort<TContext, TInput>,
        ctx: TContext,
        input: TInput
    ): Promise<void>
    {
        try
        {
            const block = port.block;
            const result = await block.handle(ctx, input);

            // Every returned field identifies an output port and its payload.
            for (const [name, data] of Object.entries(result))
            {
                if (!Object.hasOwn(block.outputs, name))
                {
                    throw new Error(`Unknown output: ${name}`);
                }

                const output = block.outputs[name];

                if (output?.target)
                {
                    this.dispatch(output.target, ctx, data);
                }
            }
        }
        catch (error)
        {
            this.errors.push(error);
        }
        finally
        {
            // Successors have already incremented pending before this point.
            if (--this.pending === 0) this.idle?.resolve();
        }
    }
}
