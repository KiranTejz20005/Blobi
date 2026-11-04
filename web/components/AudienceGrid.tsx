import React from 'react';
import { motion } from 'motion/react';
import { 
  Code2, 
  Sparkles, 
  BookOpen, 
  Palette, 
  Briefcase, 
  Layers 
} from 'lucide-react';
import { AUDIENCE_PERSONAS } from '../data/content';

export const AudienceGrid: React.FC = () => {
  const getIcon = (iconName: string) => {
    switch (iconName) {
      case 'code':
        return <Code2 className="w-5 h-5 text-[#0080ff]" />;
      case 'sparkles':
        return <Sparkles className="w-5 h-5 text-purple-600" />;
      case 'book-open':
        return <BookOpen className="w-5 h-5 text-emerald-600" />;
      case 'palette':
        return <Palette className="w-5 h-5 text-pink-600" />;
      case 'briefcase':
        return <Briefcase className="w-5 h-5 text-amber-600" />;
      case 'layers':
        return <Layers className="w-5 h-5 text-cyan-600" />;
      default:
        return <Sparkles className="w-5 h-5 text-[#0080ff]" />;
    }
  };

  const appleSpring = { type: 'spring' as const, stiffness: 350, damping: 28 };

  return (
    <section className="w-full max-w-5xl mx-auto px-4 py-16 sm:py-24">
      {/* Header */}
      <motion.div
        initial={{ opacity: 0, y: 20 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, margin: '-50px' }}
        transition={appleSpring}
        className="text-center max-w-3xl mx-auto mb-12 sm:mb-16"
      >
        <h2 className="text-3xl sm:text-5xl md:text-6xl font-extrabold tracking-[-0.035em] text-[#0d0d0d] mb-4">
          Built for the way you work
        </h2>
        <p className="text-[#4b5563] text-base sm:text-lg leading-relaxed font-normal">
          From full-stack development and autonomous AI coding agents to creative design, deep study sprints, and multi-monitor workstations, Blobi transforms your daily Windows desktop.
        </p>
      </motion.div>

      {/* 6 Cards Grid (3x2) */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5 sm:gap-6">
        {AUDIENCE_PERSONAS.map((item, idx) => (
          <motion.div
            key={item.title}
            initial={{ opacity: 0, y: 20 }}
            whileInView={{ opacity: 1, y: 0 }}
            viewport={{ once: true, margin: '-40px' }}
            transition={{ ...appleSpring, delay: idx * 0.06 }}
            whileHover={{ y: -4, scale: 1.01 }}
            whileTap={{ scale: 0.99 }}
            className="bg-[#f7f7f7] hover:bg-[#f4f4f4] border border-[#e5e5e5] hover:border-[#d4d4d8] rounded-[28px] sm:rounded-[32px] p-7 sm:p-8 flex flex-col items-start shadow-[0_1px_3px_rgba(0,0,0,0.02)] select-none transition-colors duration-200"
          >
            {/* Squircle Icon Container */}
            <div className="w-12 h-12 rounded-2xl bg-white border border-[#e5e5e5] flex items-center justify-center mb-6 shadow-xs">
              {getIcon(item.icon)}
            </div>

            {/* Title */}
            <h3 className="text-xl sm:text-2xl font-bold tracking-tight text-[#0d0d0d] mb-3">
              {item.title}
            </h3>

            {/* Description */}
            <p className="text-[#4b5563] text-sm sm:text-[15px] leading-relaxed font-normal">
              {item.description}
            </p>
          </motion.div>
        ))}
      </div>
    </section>
  );
};
