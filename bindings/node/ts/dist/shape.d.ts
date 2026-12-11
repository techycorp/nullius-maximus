import type * as Binding from "../native/binding.js";
/** How a refusal names a JS value that isn't what its position takes. */
export declare const found: (value: unknown) => string;
export declare const text: (value: unknown) => Binding.Text;
export declare const millis: (value: unknown) => Binding.Millis;
export declare const callable: (value: unknown) => Binding.Callable;
export declare const options: (value: unknown) => Binding.Options;
/** A value given where a declaration belongs: what nmax made it as, or what it is. */
export declare const ref: (value: unknown) => Binding.Ref;
export declare const refs: (value: unknown) => Binding.Refs;
export declare const clauses: (value: unknown) => Binding.ClausesValue;
export declare const needs: (value: unknown) => Binding.NeedsValue;
export declare const failsIf: (value: unknown) => Binding.FailsIfValue;
export declare const control: (value: unknown) => Binding.ControlValue;
export declare const version: (value: unknown) => Binding.VersionValue;
export declare const sources: (value: unknown) => Binding.SourcesValue;
