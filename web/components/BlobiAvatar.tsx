import React, { useState } from 'react';

interface BlobiAvatarProps {
  className?: string;
  size?: 'xs' | 'sm' | 'md' | 'lg' | 'xl' | '2xl';
  interactive?: boolean;
  withGlow?: boolean;
  alt?: string;
}

const SIZE_MAP = {
  xs: { box: 20, px: 'w-5 h-5', rounded: 'rounded-[6px]' },
  sm: { box: 24, px: 'w-6 h-6', rounded: 'rounded-[7px]' },
  md: { box: 32, px: 'w-8 h-8', rounded: 'rounded-[9px]' },
  lg: { box: 44, px: 'w-11 h-11', rounded: 'rounded-[12px]' },
  xl: { box: 64, px: 'w-16 h-16', rounded: 'rounded-[16px]' },
  '2xl': { box: 96, px: 'w-24 h-24', rounded: 'rounded-[24px]' },
};

export const BlobiAvatar: React.FC<BlobiAvatarProps> = ({
  className = '',
  size = 'md',
  interactive = true,
  withGlow = false,
  alt = 'Blobi — Dynamic Island for Windows',
}) => {
  const [isHovered, setIsHovered] = useState(false);
  const [isClicked, setIsClicked] = useState(false);
  const currentSize = SIZE_MAP[size] || SIZE_MAP.md;

  const handleClick = () => {
    if (!interactive) return;
    setIsClicked(true);
    setTimeout(() => setIsClicked(false), 450);
  };

  return (
    <div
      className={`relative inline-flex items-center justify-center select-none shrink-0 ${currentSize.px} ${
        interactive ? 'cursor-pointer' : ''
      } ${className}`}
      onMouseEnter={() => interactive && setIsHovered(true)}
      onMouseLeave={() => interactive && setIsHovered(false)}
      onClick={handleClick}
      title="Blobi — Dynamic Island for Windows"
    >
      {/* Soft ambient back-glow */}
      {withGlow && (
        <div className="absolute inset-0 rounded-2xl bg-blue-500/40 blur-lg -z-10 animate-pulse" />
      )}

      {/* Official Blobi Application Icon */}
      <div
        className={`w-full h-full overflow-hidden ${currentSize.rounded} shadow-md transition-all duration-300 ease-out ${
          isClicked
            ? 'scale-110 -translate-y-1 rotate-1 shadow-blue-500/30'
            : isHovered
            ? 'scale-105 -translate-y-0.5 shadow-lg shadow-blue-500/25 ring-1 ring-white/30'
            : 'ring-1 ring-black/10 dark:ring-white/10'
        }`}
      >
        <img
          src="/assets/aistudio/Glossy_Blue_Blob_Notch_Mascot_213428ad.png"
          alt={alt}
          className="w-full h-full object-cover select-none pointer-events-none"
          loading="eager"
          decoding="async"
        />
      </div>
    </div>
  );
};
