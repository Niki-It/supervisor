import type { InputPort } from "./block.ts";

export interface GraphContext<C extends GraphContext<C>>
{
    readonly runtime: Runtime<C>;
}

export class Runtime<TContext extends GraphContext<TContext>>
{
    private readonly signal?: AbortSignal;
    private pending = 0;
    private idle?: PromiseWithResolvers<void>;
    private errors: unknown[] = [];

    constructor(signal?: AbortSignal)
    {
        this.signal = signal;
    }

    public async whenIdle(): Promise<void>
    {
        const errors = this.errors;
        await this.idle?.promise;
        if (this.errors === errors && errors.length) this.errors = [];
        this.signal?.throwIfAborted();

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
        this.signal?.throwIfAborted();

        if (this.pending === 0)
            this.idle = Promise.withResolvers<void>();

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
            this.signal?.throwIfAborted();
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
            // Successors are queued before their parent finishes.
            if (--this.pending === 0) this.idle?.resolve();
        }
    }
}
