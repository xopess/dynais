#include "../crates/dynais-daemon/cpp/spectrum.h"
#include <cassert>
#include <limits>
using dynais::Spectrum;

int main() {
    for (int count : {4,14,32}) {
        for (int hz : {100,1000,8000}) {
            Spectrum fft(count);
            std::array<float, Spectrum::frames * 2> samples{};
            fft.push(samples.data(), 400);
            assert(!fft.analyze());
            fft.push(samples.data(), Spectrum::frames-400);
            assert(fft.analyze() && !fft.analyze());
            assert(*std::max_element(fft.levels.begin(),fft.levels.end())==0);
            for (int i=0;i<Spectrum::frames;++i) {
                samples[2*i]=std::sin(6.283185307179586 * hz * i / Spectrum::rate);
                samples[2*i+1]=-samples[2*i];
            }
            fft.push(samples.data(),Spectrum::frames);
            assert(fft.analyze());
            auto peak=std::max_element(fft.levels.begin(),fft.levels.end());
            int expected=int(std::log(hz/40.)*count/std::log(400.));
            assert(peak-fft.levels.begin()==expected && *peak>0.85f);
            for(int i=0;i<Spectrum::frames;++i) {
                samples[2*i]=std::numeric_limits<float>::quiet_NaN();
                samples[2*i+1]*=100;
            }
            fft.push(samples.data(),Spectrum::frames);
            assert(fft.analyze());
            for(float level:fft.levels) assert(std::isfinite(level) && level>=0 && level<=1);
            samples.fill(0);
            for(int i=0;i<20;++i) {
                fft.push(samples.data(),Spectrum::frames);
                assert(fft.analyze());
            }
            assert(*std::max_element(fft.levels.begin(),fft.levels.end())==0);
        }
    }
}
