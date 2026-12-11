import type { Reporter, TestModule } from "vitest/node";
export default class GuardReporter implements Reporter {
    onTestRunEnd(modules: readonly TestModule[]): void;
}
