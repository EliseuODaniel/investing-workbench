import type { HTMLAttributes, ReactNode } from 'react';
import clsx from 'clsx';

export interface CardProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  padded?: boolean;
}

export default function Card({ children, padded = true, className, ...props }: CardProps) {
  return (
    <div
      className={clsx(
        'rounded-lg border bg-white shadow-sm dark:bg-gray-800 dark:border-gray-700',
        padded && 'p-6',
        className
      )}
      {...props}
    >
      {children}
    </div>
  );
}
