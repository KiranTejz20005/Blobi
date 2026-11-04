import React, { useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { Plus, Minus, Search, HelpCircle } from 'lucide-react';
import { FAQS } from '../data/content';

export const FAQSection: React.FC = () => {
  const [openId, setOpenId] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState('');

  const toggle = (id: string) => {
    setOpenId(openId === id ? null : id);
  };

  const filteredFaqs = FAQS.filter(
    (item) =>
      item.question.toLowerCase().includes(searchQuery.toLowerCase()) ||
      item.answer.toLowerCase().includes(searchQuery.toLowerCase())
  );

  const appleSpring = { type: 'spring' as const, stiffness: 350, damping: 28 };

  return (
    <section id="faq" className="w-full max-w-4xl mx-auto px-4 py-20 sm:py-28">
      {/* Title */}
      <motion.div
        initial={{ opacity: 0, y: 20 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, margin: '-50px' }}
        transition={appleSpring}
        className="text-center max-w-2xl mx-auto mb-10 sm:mb-14"
      >
        <div className="inline-flex items-center gap-1.5 px-3.5 py-1 rounded-full bg-[#f4f4f6] border border-[#e4e4e7]/70 text-zinc-800 text-xs font-semibold mb-4 select-none shadow-xs">
          <HelpCircle className="w-3.5 h-3.5 text-[#0080ff]" />
          <span>Knowledge Base</span>
        </div>

        <h2 className="text-3xl sm:text-5xl md:text-6xl font-extrabold tracking-[-0.035em] text-[#0d0d0d] mb-4 leading-tight">
          Frequently Asked Questions
        </h2>
        <p className="text-[#4b5563] text-base sm:text-lg leading-relaxed font-normal">
          Everything you need to know about Blobi, from Windows 10 & 11 compatibility and local-first privacy
          to AI coding companions, widgets, and Lifetime Pro licensing.
        </p>

        {/* FAQ Search Filter */}
        <div className="mt-8 max-w-md mx-auto relative">
          <Search className="w-4 h-4 text-zinc-400 absolute left-3.5 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search questions (e.g. Free, Windows 11, Cursor, privacy)..."
            aria-label="Search frequently asked questions"
            className="w-full pl-10 pr-10 py-2.5 rounded-full bg-white border border-[#e3e3e3] text-sm text-[#0d0d0d] placeholder:text-zinc-400 focus:outline-none focus:border-[#0080ff] focus:ring-2 focus:ring-[#0080ff]/15 transition shadow-xs"
          />
          {searchQuery && (
            <button
              onClick={() => setSearchQuery('')}
              className="absolute right-3.5 top-1/2 -translate-y-1/2 text-xs text-zinc-400 hover:text-zinc-700 cursor-pointer"
              aria-label="Clear search query"
            >
              Clear
            </button>
          )}
        </div>
      </motion.div>

      {/* Accordion List */}
      <div className="space-y-3">
        {filteredFaqs.length === 0 ? (
          <div className="text-center py-12 text-[#71717a] text-sm bg-white border border-[#e3e3e3] rounded-2xl">
            No questions found matching "{searchQuery}".
          </div>
        ) : (
          filteredFaqs.map((faq, idx) => {
            const isOpen = openId === faq.id;
            const panelId = `faq-panel-${faq.id}`;
            const headerId = `faq-header-${faq.id}`;

            return (
              <motion.div
                key={faq.id}
                initial={{ opacity: 0, y: 15 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: true, margin: '-30px' }}
                transition={{ ...appleSpring, delay: idx * 0.03 }}
                className="rounded-2xl sm:rounded-[28px] bg-[#f7f7f7] border border-[#e5e5e5] overflow-hidden shadow-[0_1px_3px_rgba(0,0,0,0.02)] transition-colors hover:border-zinc-300"
              >
                <button
                  id={headerId}
                  onClick={() => toggle(faq.id)}
                  aria-expanded={isOpen}
                  aria-controls={panelId}
                  className="w-full px-6 py-5 sm:px-8 sm:py-6 flex items-center justify-between text-left gap-4 cursor-pointer select-none"
                >
                  <span className="font-bold text-[#0d0d0d] text-base sm:text-lg tracking-tight">
                    {faq.question}
                  </span>
                  <div className="w-8 h-8 rounded-full bg-white border border-[#e5e5e5] flex items-center justify-center shrink-0 text-zinc-700 shadow-xs">
                    <Plus 
                      className={`w-4 h-4 transition-transform duration-300 ease-[cubic-bezier(0.16,1,0.3,1)] ${
                        isOpen ? 'rotate-45 text-[#0080ff]' : 'rotate-0'
                      }`} 
                    />
                  </div>
                </button>

                <AnimatePresence initial={false}>
                  {isOpen && (
                    <motion.div
                      id={panelId}
                      role="region"
                      aria-labelledby={headerId}
                      initial={{ height: 0, opacity: 0 }}
                      animate={{ height: 'auto', opacity: 1 }}
                      exit={{ height: 0, opacity: 0 }}
                      transition={{ duration: 0.25, ease: [0.16, 1, 0.3, 1] }}
                      className="overflow-hidden"
                    >
                      <div className="px-6 pb-6 sm:px-8 sm:pb-8 pt-1 text-[#4b5563] text-sm sm:text-base leading-relaxed border-t border-zinc-100">
                        {faq.answer}
                      </div>
                    </motion.div>
                  )}
                </AnimatePresence>
              </motion.div>
            );
          })
        )}
      </div>
    </section>
  );
};
