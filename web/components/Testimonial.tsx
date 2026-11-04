import React from 'react';
import { motion } from 'motion/react';
import { Star } from 'lucide-react';
import { BlobiAvatar } from './BlobiAvatar';

interface TestimonialProps {
  benefit: string;
  tagline: string;
  detail: string;
  authorTitle?: string;
  avatarSrc?: string;
}

export const Testimonial: React.FC<TestimonialProps> = ({
  benefit,
  tagline,
  detail,
  authorTitle,
  avatarSrc,
}) => {
  return (
    <motion.div
      initial={{ opacity: 0, y: 24 }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: '-50px' }}
      transition={{ type: 'spring', stiffness: 350, damping: 28 }}
      className="w-full max-w-3xl mx-auto px-4 my-14 sm:my-20 text-center select-none"
    >
      {/* 5 Stars Rating */}
      <div className="flex items-center justify-center gap-1 mb-4">
        {[...Array(5)].map((_, i) => (
          <Star key={i} className="w-4 h-4 fill-amber-400 text-amber-400" />
        ))}
      </div>

      {/* Dynamic Island Category Tag */}
      {benefit && (
        <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-blue-50 text-[#0080ff] text-xs font-semibold uppercase tracking-wider mb-4 border border-blue-100/80">
          <span className="w-1.5 h-1.5 rounded-full bg-[#0080ff] animate-pulse" />
          <span>{benefit}</span>
        </div>
      )}

      {/* Primary Statement */}
      <blockquote className="font-instrument italic font-normal text-2xl sm:text-3xl md:text-4xl text-[#0d0d0d] tracking-[-0.01em] leading-snug mb-3 max-w-2xl mx-auto">
        “{tagline}”
      </blockquote>

      {/* Supporting Detail */}
      <p className="text-[#555555] text-sm sm:text-base leading-relaxed mb-6 max-w-xl mx-auto font-normal">
        {detail}
      </p>

      {/* Blobi Signature & Author */}
      <div className="flex items-center justify-center gap-3">
        {avatarSrc ? (
          <img
            src={avatarSrc}
            alt="Author preview"
            className="w-10 h-10 rounded-full object-cover border border-zinc-200 shadow-xs"
          />
        ) : (
          <BlobiAvatar size="sm" />
        )}
        <div className="text-left">
          <div className="font-bold text-[#0d0d0d] text-xs sm:text-sm">
            Blobi for Windows
          </div>
          {authorTitle && (
            <div className="text-[#71717a] text-[11px] font-medium">
              {authorTitle}
            </div>
          )}
        </div>
      </div>
    </motion.div>
  );
};
