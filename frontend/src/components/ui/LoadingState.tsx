export interface LoadingStateProps {
  message?: string;
  /** Progress percentage 0-100. When provided, renders a progress bar under the spinner. */
  progress?: number;
}

export default function LoadingState({ message, progress }: LoadingStateProps) {
  const clampedProgress =
    progress === undefined ? undefined : Math.min(100, Math.max(0, Math.round(progress)));
  return (
    <div role="status" aria-live="polite" className="flex flex-col items-center justify-center py-12">
      <div
        aria-hidden="true"
        className="mb-4 h-12 w-12 animate-spin rounded-full border-b-2 border-primary-600"
      />
      {message && <p className="text-center text-gray-600 dark:text-gray-300">{message}</p>}
      {clampedProgress !== undefined && (
        <div className="mt-4 w-64 max-w-full">
          <div
            role="progressbar"
            aria-valuenow={clampedProgress}
            aria-valuemin={0}
            aria-valuemax={100}
            className="h-2 w-full overflow-hidden rounded-full bg-gray-200 dark:bg-gray-700"
          >
            <div
              className="h-full rounded-full bg-primary-600 transition-[width]"
              style={{ width: `${clampedProgress}%` }}
            />
          </div>
          <p className="mt-2 text-center text-xs text-gray-500 dark:text-gray-400">
            {clampedProgress}%
          </p>
        </div>
      )}
    </div>
  );
}
