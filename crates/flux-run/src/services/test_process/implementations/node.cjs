// TAP omits the file of passing tests. Keep that information on the wire.
module.exports = async function* (source) {
    for await (const { type, data } of source) {
        const { name, nesting, file, line, column, details, skip, todo, message } = data;
        switch (type) {
            case "test:start":
            case "test:pass":
            case "test:fail":
            case "test:stdout":
            case "test:stderr":
            case "test:diagnostic":
            case "test:summary": {
                const cause = details?.error?.cause ?? details?.error;
                const event = {
                    type, name, nesting, file, line, column, message, skip, todo,
                    suite: details?.type === "suite",
                    ms: details?.duration_ms,
                    error: cause && (cause.stack || String(cause)),
                };
                yield "flux-node " + JSON.stringify(event) + "\n";
            }
        }
    }
};
