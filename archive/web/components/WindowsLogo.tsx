import React from 'react';

interface WindowsLogoProps {
  className?: string;
}

export const WindowsLogo: React.FC<WindowsLogoProps> = ({ className = "w-4 h-4" }) => {
  return (
    <svg 
      viewBox="0 0 24 24" 
      className={className} 
      fill="currentColor"
      aria-hidden="true"
    >
      {/* Windows 4-quadrant tiles */}
      <rect x="2" y="2" width="9" height="9" rx="1" />
      <rect x="13" y="2" width="9" height="9" rx="1" />
      <rect x="2" y="13" width="9" height="9" rx="1" />
      <rect x="13" y="13" width="9" height="9" rx="1" />
    </svg>
  );
};
