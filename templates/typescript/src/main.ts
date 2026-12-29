import { run } from "./workflow.ts";

try
{
    await run(process.argv.slice(2));
}
catch (error)
{
    console.error(error);
    process.exitCode = 1;
}
