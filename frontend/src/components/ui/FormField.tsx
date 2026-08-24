import {
  cloneElement,
  isValidElement,
  useId,
  type InputHTMLAttributes,
  type ReactElement,
  type ReactNode,
} from 'react';

export interface FormFieldProps {
  label: string;
  hint?: string;
  error?: string | null;
  required?: boolean;
  id?: string;
  /** Render prop: receives the id the control must use to stay associated with the label. */
  children: (controlId: string) => ReactNode;
}

export default function FormField({ label, hint, error, required, id, children }: FormFieldProps) {
  const generatedId = useId();
  const controlId = id ?? generatedId;
  const hintId = `${controlId}-hint`;
  const errorId = `${controlId}-error`;
  const control = children(controlId);
  const describedBy = error ? errorId : hint ? hintId : undefined;
  const enhancedControl = isValidElement(control)
    ? cloneElement(
        control as ReactElement<InputHTMLAttributes<HTMLInputElement>>,
        {
          'aria-describedby': describedBy,
          'aria-invalid': error ? true : undefined,
          'aria-required': required ? true : undefined,
          required: required || undefined,
        }
      )
    : control;

  return (
    <div className="space-y-1.5">
      <label
        htmlFor={controlId}
        className="block text-sm font-medium leading-none text-gray-700 dark:text-gray-300"
      >
        {label}
        {required && (
          <span className="ml-1 text-danger-600 dark:text-danger-500" aria-hidden="true">
            *
          </span>
        )}
      </label>
      {enhancedControl}
      {error ? (
        <p id={errorId} role="alert" className="text-xs text-danger-600 dark:text-danger-500">
          {error}
        </p>
      ) : hint ? (
        <p id={hintId} className="text-xs text-gray-500 dark:text-gray-400">
          {hint}
        </p>
      ) : null}
    </div>
  );
}
