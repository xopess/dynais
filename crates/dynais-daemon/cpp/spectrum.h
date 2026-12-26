#pragma once
#include <algorithm>
#include <array>
#include <cmath>
#include <complex>
#include <cstdint>
#include <cstring>

namespace dynais {
// One complex FFT packs left and right. Summing mirrored powers preserves
// both channels, including an anti-phase stereo signal. No audio leaves here.
class Spectrum {
    using Bin = std::complex<float>;
    static constexpr float tau = 6.283185307179586f;
  public:
    static constexpr int frames = 2048, rate = 48000;
    std::array<float, 32> levels{};
    int count;
    explicit Spectrum(int bands) : count(std::clamp(bands, 4, 32)) {
        for (int i=0; i<frames; ++i) {
            window[i] = 0.5f - 0.5f * std::cos(tau*i/(frames-1));
            if (i < frames / 2) twiddle[i] = std::polar(1.f, -tau*i/frames);
        }
        for(int k=1;k<frames/2;++k) {
            const float hz = float(k * rate) / frames;
            band[k] = std::clamp(int(std::log(hz / 40.f) * count / std::log(400.f)), 0, count-1);
        }
    }
    // Copy a bounded part of the mapped stream buffer. Keep only the newest
    // complete window when the loop is late.
    void push(const void *data, size_t n) {
        auto *p = static_cast<const uint8_t *>(data);
        while(n) {
            const auto take=std::min(n,frames-cursor);
            std::memcpy(input.data()+2*cursor,p,take*2*sizeof(float));
            cursor+=take; n-=take; p+=take*2*sizeof(float);
            if(cursor==frames) {
                input.swap(ready);
                cursor=0;
                full=true;
            }
        }
    }
    bool analyze() {
        if (!full) return false;
        full=false;
        auto sample=[](float x){return std::isfinite(x) ? std::clamp(x,-1.f,1.f) : 0.f;};
        for(int i=0,j=0;i<frames;++i) {
            bins[j] = Bin(sample(ready[2*i]),sample(ready[2*i+1]))*window[i];
            int bit=frames/2;
            while(bit && (j&bit)){j^=bit;bit>>=1;}
            j^=bit;
        }
        for (int size=2;size<=frames;size*=2)
            for(int base=0;base<frames;base+=size)
                for(int k=0;k<size/2;++k){
                    auto a=bins[base+k];
                    auto b=bins[base+k+size/2]*twiddle[k*(frames/size)];
                    bins[base+k]=a+b;
                    bins[base+k+size/2]=a-b;
                }
        std::array<float,32> peak{};
        auto power = [&](int k) {
            return (std::norm(bins[k]) + std::norm(bins[frames-k])) * (4.f/(frames*frames));
        };
        float left=0, mid=power(1);
        for(int k=1;k<frames/2;++k){
            const float right=power(k+1);
            int index=band[k];
            // Estimate the centre of a Hann-windowed peak between FFT bins.
            // Only peaks straddling a band boundary need interpolation.
            if (k>1 && k+1<frames/2 && band[k-1]!=band[k+1] &&
                mid>1e-7f && mid>left && mid>right) {
                const auto a=std::log(std::max(left,1e-20f));
                const auto b=std::log(mid);
                const auto c=std::log(std::max(right,1e-20f));
                const auto curvature=(a-b)+(c-b);
                if (curvature < -1e-6f) {
                    const float hz=(k+0.5f*(a-c)/curvature)*rate/frames;
                    index=std::clamp(int(std::log(hz/40.f)*count/std::log(400.f)),0,count-1);
                }
            }
            peak[index]=std::max(peak[index],mid);
            left=mid;
            mid=right;
        }
        for(int i=0;i<count;++i){
            const float value=std::clamp(1.f+std::log10(std::max(peak[i],1e-7f))/6.f,0.f,1.f);
            levels[i]=std::max(value,levels[i]*0.73f);
            if(levels[i]<0.004f) levels[i]=0;
        }
        return true;
    }
  private:
    size_t cursor=0;
    bool full=false;
    std::array<float,frames*2> input{},ready{};
    std::array<Bin,frames> bins{};
    std::array<Bin,frames/2> twiddle{};
    std::array<float,frames> window{};
    std::array<int,frames/2> band{};
};
}
